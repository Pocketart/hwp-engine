//! A table in a cell that is higher than the page shows each line on a page, also if it is inline.
//! Hancom's program cuts such a table at the end of the paper. This engine never loses text.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;
use std::collections::BTreeMap;

const LONG: &str = "samples/long-nested-tables/inline-long-row-87";

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

fn marks(text: &str) -> impl Iterator<Item = usize> + '_ {
    text.split('L')
        .skip(1)
        .filter_map(|mark| mark.get(..4)?.parse().ok())
}

/// The marks that each page shows, on the paper and in each cell that cuts its text.
fn pages(doc: &DocumentCore) -> Vec<Vec<usize>> {
    fn walk(node: &RenderNode, start: f64, end: f64, out: &mut Vec<usize>) {
        let (mut start, mut end) = (start, end);
        match &node.node_type {
            RenderNodeType::TableCell(cell) if cell.clip => {
                start = start.max(node.bbox.y - 1.0);
                end = end.min(node.bbox.y + node.bbox.height + 1.0);
            }
            RenderNodeType::TextRun(run)
                if (start..=end).contains(&(node.bbox.y + run.baseline)) =>
            {
                out.extend(marks(&run.text));
            }
            _ => {}
        }
        for child in &node.children {
            walk(child, start, end, out);
        }
    }
    (0..doc.page_count())
        .map(|index| {
            let tree = doc.build_page_render_tree(index).unwrap();
            let mut out = Vec::new();
            walk(&tree.root, 0.0, tree.root.bbox.height, &mut out);
            out
        })
        .collect()
}

fn assert_all_shown(name: &str, pages: &[Vec<usize>], last: usize) {
    let mut count = BTreeMap::new();
    for mark in pages.iter().flatten() {
        *count.entry(*mark).or_insert(0) += 1;
    }
    let other: Vec<usize> = (1..=last)
        .filter(|mark| count.get(mark) != Some(&1))
        .collect();
    let sizes: Vec<usize> = pages.iter().map(Vec::len).collect();
    assert!(
        other.is_empty(),
        "{name}: marks {other:?} are not on one page, pages {sizes:?}"
    );
}

/// The place of the nested table: paragraph of the text, control, cell, paragraph, control.
fn nested_table(doc: &DocumentCore) -> [usize; 5] {
    let table_of = |paragraph: &Paragraph| {
        (paragraph.controls.iter()).position(|control| matches!(control, Control::Table(_)))
    };
    let paragraphs = &doc.document().sections[0].paragraphs;
    let (host, control) = (paragraphs.iter().enumerate())
        .find_map(|(index, paragraph)| Some((index, table_of(paragraph)?)))
        .unwrap();
    let Control::Table(outer) = &paragraphs[host].controls[control] else {
        unreachable!()
    };
    (outer.cells.iter().enumerate())
        .find_map(|(cell, inner)| {
            (inner.paragraphs.iter().enumerate()).find_map(|(paragraph, inner)| {
                Some([host, control, cell, paragraph, table_of(inner)?])
            })
        })
        .unwrap()
}

#[test]
fn an_inline_table_higher_than_a_page_shows_each_line() {
    for kind in ["hwp", "hwpx"] {
        let name = format!("{LONG}.{kind}");
        let doc = open(&name);
        assert_all_shown(&name, &pages(&doc), 87);
    }
}

/// The kept pages after an edit are the pages of a new layout of the same document.
fn assert_new_layout(what: &str, doc: &mut DocumentCore) -> Vec<Vec<usize>> {
    let kept = pages(doc);
    let copies = doc.normalized_copies();
    doc.normalize_all_sections_again();
    assert_eq!(copies, doc.normalized_copies(), "{what}: the copy is old");
    let new = pages(&open_again(doc));
    assert_eq!(kept, new, "{what}: the pages are not those of a new layout");
    kept
}

fn open_again(doc: &DocumentCore) -> DocumentCore {
    let mut again = DocumentCore::new_empty();
    again.set_document(doc.document().clone());
    again
}

/// A deletion of text does not change the height that an HWPX file declares for its tables. Here,
/// each table declares the height of the text that is left, in HWPUNIT.
fn with_short_heights(doc: &DocumentCore, place: [usize; 5]) -> DocumentCore {
    let [host, control, cell, paragraph, inner] = place;
    let mut document = doc.document().clone();
    let Control::Table(outer) = &mut document.sections[0].paragraphs[host].controls[control] else {
        unreachable!()
    };
    let Control::Table(table) = &mut outer.cells[cell].paragraphs[paragraph].controls[inner] else {
        unreachable!()
    };
    table.common.height = 47_000;
    outer.common.height = 52_000;
    let mut again = DocumentCore::new_empty();
    again.set_document(document);
    again
}

/// The table goes over the end of the page with more text, and fits again with less text.
#[test]
fn an_edit_decides_again_if_the_table_fits() {
    for kind in ["hwp", "hwpx"] {
        let mut doc = open(&format!("{LONG}.{kind}"));
        let [host, control, cell, paragraph, inner] = nested_table(&doc);
        let Control::Table(outer) = &doc.document().sections[0].paragraphs[host].controls[control]
        else {
            unreachable!()
        };
        let Control::Table(table) = &outer.cells[cell].paragraphs[paragraph].controls[inner] else {
            unreachable!()
        };
        let (long, lines) = (table.cells.iter().enumerate())
            .map(|(index, cell)| (index, cell.paragraphs.len()))
            .max_by_key(|&(_, lines)| lines)
            .unwrap();
        let path = |line: usize| [(control, cell, paragraph), (inner, long, line)];
        // The rows of an open document stay as high as they were at the start. Thus the test
        // starts with a table that fits.
        doc.delete_range_in_cell_by_path(0, host, &path(0), 20, 0, lines - 1, 5)
            .unwrap();
        let mut doc = with_short_heights(&doc, [host, control, cell, paragraph, inner]);
        assert_eq!(pages(&doc).len(), 1, "{kind}");

        let fits = doc.save_snapshot_native();
        let short = pages(&doc);
        for line in 0..60 {
            doc.split_paragraph_in_cell_by_path(0, host, &path(line), 0, None)
                .unwrap();
        }
        let long = doc.save_snapshot_native();
        let higher = assert_new_layout("a table that does not fit", &mut doc);
        assert_all_kept("a table that does not fit", &short, &higher);
        assert!(higher.len() > 1);

        doc.delete_range_in_cell_by_path(0, host, &path(0), 0, 0, 60, 0)
            .unwrap();
        assert_eq!(assert_new_layout("less text", &mut doc), short);
        doc.restore_snapshot_native(long).unwrap();
        assert_eq!(assert_new_layout("undo of less text", &mut doc), higher);
        doc.restore_snapshot_native(fits).unwrap();
        assert_eq!(assert_new_layout("undo of more text", &mut doc), short);
    }
}

fn assert_all_kept(what: &str, before: &[Vec<usize>], after: &[Vec<usize>]) {
    let sorted = |pages: &[Vec<usize>]| {
        let mut all: Vec<usize> = pages.iter().flatten().copied().collect();
        all.sort_unstable();
        all
    };
    assert_eq!(sorted(before), sorted(after), "{what}");
}

/// Only the copy for the layout has a table that can divide.
#[test]
fn the_document_and_the_saved_file_keep_the_inline_table() {
    let inline = |doc: &DocumentCore| {
        let [host, control, cell, paragraph, inner] = nested_table(doc);
        let Control::Table(outer) = &doc.document().sections[0].paragraphs[host].controls[control]
        else {
            unreachable!()
        };
        let Control::Table(table) = &outer.cells[cell].paragraphs[paragraph].controls[inner] else {
            unreachable!()
        };
        let common = &table.common;
        let place = format!("{:?} {:?} {:?}", table.page_break, common, table.attr);
        (common.treat_as_char, place)
    };
    for kind in ["hwp", "hwpx"] {
        let doc = open(&format!("{LONG}.{kind}"));
        assert!(pages(&doc).len() > 2);
        let before = inline(&doc);
        assert!(before.0, "{kind}: the document has another table");
        let bytes = if kind == "hwp" {
            doc.export_hwp_native().unwrap()
        } else {
            doc.export_hwpx_native().unwrap()
        };
        let saved = DocumentCore::from_bytes(&bytes).unwrap();
        assert_eq!(before, inline(&saved), "{kind}");
    }
}

/// A merged cell gives its height to its last row, and this row has no line to divide at.
#[test]
fn a_merged_cell_longer_than_a_page_shows_each_line() {
    for form in ["inline", "floating"] {
        for kind in ["hwp", "hwpx"] {
            let name = format!("samples/long-nested-tables/{form}-long-merged-cell-90.{kind}");
            assert_all_shown(&name, &pages(&open(&name)), 90);
        }
    }
}

/// The nested table was not in the height for the alignment, so the text started too low.
#[test]
fn centered_text_with_a_nested_table_stays_in_its_cell() {
    for (name, last) in [("centered-cell-78", 78), ("centered-merged-cell-43", 43)] {
        let name = format!("samples/long-nested-tables/{name}.hwpx");
        assert_all_shown(&name, &pages(&open(&name)), last);
    }
}

/// The first two rows have only merged cells. They ended on page 3 but kept their height after it.
#[test]
fn rows_of_merged_cells_take_no_space_after_their_last_page() {
    let name = "samples/long-nested-tables/merged-rows-329.hwpx";
    assert_all_shown(name, &pages(&open(name)), 329);
}

/// The file saved a space above the text of this cell, and the last line starts below the cell.
/// Hancom's program shows it at 1432.7 px, over the end of the cell.
#[test]
fn text_at_the_top_of_a_cell_keeps_its_place_over_the_end_of_the_cell() {
    fn place(node: &RenderNode, end: f64) -> Option<f64> {
        let mut end = end;
        match &node.node_type {
            RenderNodeType::TableCell(cell) if cell.clip => {
                end = end.min(node.bbox.y + node.bbox.height + 1.0);
            }
            RenderNodeType::TextRun(run) if run.text.contains("확인하십시오") => {
                return Some(node.bbox.y + run.baseline).filter(|&y| y <= end);
            }
            _ => {}
        }
        node.children.iter().find_map(|child| place(child, end))
    }
    let doc = open("samples/21_언어_기출_편집가능본.hwp");
    let tree = doc.build_page_render_tree(14).unwrap();
    let y = place(&tree.root, tree.root.bbox.height).expect("the last line is cut");
    assert!((y - 1432.7).abs() < 1.0, "{y}");
}
