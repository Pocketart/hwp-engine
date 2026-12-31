//! An underline, a strikethrough, a highlight and a color in a table cell move no letter, thus they need no page layout.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::{thread_tables_measured, WorkCounters};
use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;
use std::mem::discriminant;

const WASTE: &str = "samples/issue10455/cheonan-waste-plan-full-252p.hwp";
const TAXI: &str = "samples/issue10486/cheongju-taxi-report-173p.hwp";
const PAINT: [&str; 4] = [
    r##"{"underline":true,"underlineType":"Bottom","underlineColor":"#00aa00"}"##,
    r#"{"strikethrough":true}"#,
    r##"{"shadeColor":"#ffff00"}"##,
    r##"{"textColor":"#c00000"}"##,
];

type Path = Vec<(usize, usize, usize)>;

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// Paragraphs that the page layout places, and tables that it measures.
fn work(edit: impl FnOnce()) -> [u64; 2] {
    let now = || {
        [
            WorkCounters::current().typeset_paragraphs,
            thread_tables_measured(),
        ]
    };
    let before = now();
    edit();
    let after = now();
    [after[0] - before[0], after[1] - before[1]]
}

/// Each box of a page, and each text with its style.
fn boxes(node: &RenderNode, out: &mut String) {
    use std::fmt::Write;
    let b = &node.bbox;
    write!(
        out,
        "{:?} {} {} {} {} ",
        discriminant(&node.node_type),
        b.x,
        b.y,
        b.width,
        b.height
    )
    .unwrap();
    if let RenderNodeType::TextRun(run) = &node.node_type {
        let style = &run.style;
        write!(
            out,
            "{} {:?} {:?} {:?} {:?} {:?}",
            run.text,
            style.color,
            style.shade_color,
            style.underline,
            style.underline_color,
            style.strikethrough
        )
        .unwrap();
    }
    out.push('\n');
    for child in &node.children {
        boxes(child, out);
    }
}

fn page(doc: &DocumentCore, page: u32) -> String {
    let mut out = String::new();
    boxes(&doc.build_page_render_tree(page).unwrap().root, &mut out);
    out
}

fn assert_pages_of_a_full_layout(doc: &DocumentCore, name: &str) {
    let mut full = DocumentCore::new_empty();
    full.set_document(doc.document().clone());
    assert_eq!(doc.page_count(), full.page_count(), "{name}");
    for number in 0..doc.page_count() {
        assert!(
            page(doc, number) == page(&full, number),
            "{name}: page {}",
            number + 1
        );
    }
}

/// All paragraphs of text in the cells of tables, with this number of tables around them.
fn cells(doc: &DocumentCore, depth: usize) -> Vec<(usize, usize, Path)> {
    cells_with(doc, depth, |controls| controls.is_empty())
}

fn cells_with(
    doc: &DocumentCore,
    depth: usize,
    fits: fn(&[Control]) -> bool,
) -> Vec<(usize, usize, Path)> {
    fn walk(
        paragraph: &Paragraph,
        depth: usize,
        fits: fn(&[Control]) -> bool,
        path: &mut Path,
        out: &mut Vec<Path>,
    ) {
        if path.len() == depth {
            if fits(&paragraph.controls) && paragraph.text.trim().chars().count() > 3 {
                out.push(path.clone());
            }
            return;
        }
        for (c, control) in paragraph.controls.iter().enumerate() {
            let Control::Table(table) = control else {
                continue;
            };
            for (i, cell) in table.cells.iter().enumerate() {
                for (p, paragraph) in cell.paragraphs.iter().enumerate() {
                    path.push((c, i, p));
                    walk(paragraph, depth, fits, path, out);
                    path.pop();
                }
            }
        }
    }
    let mut out = Vec::new();
    for (s, section) in doc.document().sections.iter().enumerate() {
        for (p, paragraph) in section.paragraphs.iter().enumerate() {
            let mut paths = Vec::new();
            walk(paragraph, depth, fits, &mut Vec::new(), &mut paths);
            out.extend(paths.into_iter().map(|path| (s, p, path)));
        }
    }
    out
}

/// Formats in the cell in the middle of the document. The first one is the first edit after the document is opened.
fn paint(path: &str, depth: usize) {
    paint_beside(path, depth, |controls| controls.is_empty());
}

fn paint_beside(path: &str, depth: usize, fits: fn(&[Control]) -> bool) {
    let mut doc = open(path);
    let places = cells_with(&doc, depth, fits);
    let (s, p, cell) = &places[places.len() / 2];
    let before: Vec<_> = (0..doc.page_count())
        .map(|number| page(&doc, number))
        .collect();
    let runs = doc
        .get_char_shape_runs_in_cell_by_path_native(*s, *p, cell, 0, 3)
        .unwrap();
    for format in PAINT {
        let work = work(|| {
            doc.apply_char_format_in_cell_by_path(*s, *p, cell, 0, 3, format)
                .unwrap();
        });
        assert_eq!(work, [0; 2], "{path} {cell:?}: {format}");
    }
    let changed = (0..doc.page_count())
        .filter(|&number| page(&doc, number) != before[number as usize])
        .count();
    assert!(changed > 0, "{path}: the paint is not on a page");
    assert_pages_of_a_full_layout(&doc, path);

    let undo = work(|| {
        doc.set_char_shape_runs_in_cell_by_path_native(*s, *p, cell, 0, 3, &runs)
            .unwrap();
    });
    assert_eq!(undo, [0; 2], "{path}: undo");
    for (number, before) in before.iter().enumerate() {
        assert!(
            page(&doc, number as u32) == *before,
            "{path}: page {number} after the undo"
        );
    }
}

#[test]
fn the_next_page_layout_has_the_paint_too() {
    let path = "samples/k-water-rfp-2024.hwp";
    let mut doc = open(path);
    let places = cells(&doc, 1);
    let (s, p, cell) = &places[places.len() / 2];
    doc.apply_char_format_in_cell_by_path(*s, *p, cell, 0, 3, PAINT[3])
        .unwrap();
    doc.split_paragraph_native(*s, 0, 0, None).unwrap();
    assert_pages_of_a_full_layout(&doc, path);
}

#[test]
fn in_a_cell_of_a_long_plan() {
    paint(WASTE, 1);
}

#[test]
fn in_a_cell_of_a_long_report() {
    paint(TAXI, 1);
}

#[test]
fn in_a_cell_of_an_exam_with_two_columns() {
    paint("samples/exam_kor.hwp", 1);
}

#[test]
fn in_a_table_in_a_cell() {
    paint("samples/issue6442/access_pass_form.hwp", 2);
}

#[test]
fn beside_an_object_in_the_cell() {
    let exam = "samples/exam_kor.hwp";
    paint_beside(exam, 1, |controls| {
        matches!(controls, [Control::Shape(_) | Control::Picture(_)])
    });
}

fn beside_a_table(path: &str) {
    paint_beside(path, 1, |controls| {
        controls
            .iter()
            .any(|control| matches!(control, Control::Table(_)))
    });
}

#[test]
fn beside_a_table_in_the_cell_of_a_report() {
    beside_a_table("samples/issue8677/1411000-201000007_final_report.hwp");
}

#[test]
fn beside_a_table_in_the_cell_of_a_plan() {
    beside_a_table("samples/issue8485_police_university_plan.hwp");
}

#[test]
fn an_undo_of_paint_on_letters_with_two_sizes() {
    let mut doc = open(TAXI);
    let larger = r#"{"fontSize":1300}"#;
    let places = cells(&doc, 1);
    let (s, p, cell) = &places[places.len() / 2];
    let is_text = |text: &Paragraph| text.controls.is_empty() && text.text.trim().len() > 30;
    let q = (doc.document().sections[*s].paragraphs.iter())
        .position(is_text)
        .unwrap();
    doc.apply_char_format_in_cell_by_path(*s, *p, cell, 0, 1, larger)
        .unwrap();
    doc.apply_char_format_native(*s, q, 0, 1, larger).unwrap();
    let in_cell = (doc.get_char_shape_runs_in_cell_by_path_native(*s, *p, cell, 0, 3)).unwrap();
    let in_text = doc.get_char_shape_runs_native(*s, q, 0, 3).unwrap();
    for format in PAINT {
        doc.apply_char_format_in_cell_by_path(*s, *p, cell, 0, 3, format)
            .unwrap();
        doc.apply_char_format_native(*s, q, 0, 3, format).unwrap();
        let undo = work(|| {
            doc.set_char_shape_runs_in_cell_by_path_native(*s, *p, cell, 0, 3, &in_cell)
                .unwrap();
            doc.set_char_shape_runs_native(*s, q, 0, 3, &in_text)
                .unwrap();
        });
        assert_eq!(undo, [0; 2], "{format}");
    }
    assert_pages_of_a_full_layout(&doc, TAXI);
}

#[test]
fn after_a_letter_in_the_same_cell() {
    let mut doc = open(TAXI);
    let places = cells(&doc, 1);
    let (s, p, cell) = &places[places.len() / 2];
    let (c, i, inner) = cell[0];
    for letter in ["가", "나"] {
        doc.insert_text_in_cell_native(*s, *p, c, i, inner, 1, letter)
            .unwrap();
    }
    let work = work(|| {
        doc.apply_char_format_in_cell_native(*s, *p, c, i, inner, 0, 3, PAINT[0])
            .unwrap();
    });
    assert_eq!(work, [0; 2]);
    assert_pages_of_a_full_layout(&doc, TAXI);
}

#[test]
fn a_format_that_moves_letters_makes_a_page_layout() {
    let mut doc = open(TAXI);
    let places = cells(&doc, 1);
    let (s, p, cell) = &places[places.len() / 2];
    for format in [r#"{"bold":true}"#, r#"{"fontSize":2000}"#] {
        let [placed, _] = work(|| {
            doc.apply_char_format_in_cell_by_path(*s, *p, cell, 0, 3, format)
                .unwrap();
        });
        assert!(placed > 0, "{format}");
    }
    assert_pages_of_a_full_layout(&doc, TAXI);
}
