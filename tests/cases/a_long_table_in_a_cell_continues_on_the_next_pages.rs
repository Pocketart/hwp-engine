//! A table in a cell that is higher than the page shows each line on a page, also if it is inline.
//! Hancom's program cuts such a table at the end of the paper. This engine never loses text.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::renderer::render_tree::{BoundingBox, RenderNode, RenderNodeType};
use rhwp::DocumentCore;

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
    let marks = |page: Vec<(usize, BoundingBox)>| page.into_iter().map(|(mark, _)| mark).collect();
    places(doc).into_iter().map(marks).collect()
}

/// The marks that each page shows, with their places.
fn places(doc: &DocumentCore) -> Vec<Vec<(usize, BoundingBox)>> {
    fn walk(node: &RenderNode, start: f64, end: f64, out: &mut Vec<(usize, BoundingBox)>) {
        let (mut start, mut end) = (start, end);
        match &node.node_type {
            RenderNodeType::TableCell(cell) if cell.clip => {
                start = start.max(node.bbox.y - 1.0);
                end = end.min(node.bbox.y + node.bbox.height + 1.0);
            }
            RenderNodeType::TextRun(run)
                if (start..=end).contains(&(node.bbox.y + run.baseline)) =>
            {
                out.extend(marks(&run.text).map(|mark| (mark, node.bbox)));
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

/// The marks that are on no page, on more than one page, or on another line.
fn misplaced(places: &[Vec<(usize, BoundingBox)>], last: usize) -> Vec<usize> {
    let mut count = vec![0; last + 1];
    for (mark, _) in places.iter().flatten() {
        count[*mark] += 1;
    }
    for page in places {
        for (index, (mark, a)) in page.iter().enumerate() {
            for (other, b) in &page[index + 1..] {
                if (a.x + a.width).min(b.x + b.width) - a.x.max(b.x) > 4.0
                    && (a.y + a.height).min(b.y + b.height) - a.y.max(b.y) > 4.0
                {
                    count[*mark] = 0;
                    count[*other] = 0;
                }
            }
        }
    }
    (1..=last).filter(|&mark| count[mark] != 1).collect()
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

/// `README.md` of the folder says what each document shows. The name ends with the number of lines.
#[test]
fn each_document_of_the_folder_shows_each_line() {
    let mut names: Vec<String> = std::fs::read_dir("samples/long-nested-tables")
        .unwrap()
        .map(|file| file.unwrap().path().to_str().unwrap().to_owned())
        .filter(|name| name.contains(".hwp") && !name.contains("low-declared-height"))
        .collect();
    names.sort();
    let wrong: Vec<String> = (names.iter())
        .filter_map(|name| {
            let number = name.rsplit_once('-')?.1.split_once('.')?.0;
            let places = places(&open(name));
            let marks = misplaced(&places, number.parse().unwrap());
            let sizes: Vec<usize> = places.iter().map(Vec::len).collect();
            (!marks.is_empty()).then(|| format!("{name}: marks {marks:?}, pages {sizes:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "not on one page\n{}", wrong.join("\n"));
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

/// The cell of the nested table with the most lines, and the number of its lines.
fn long_cell(doc: &DocumentCore, place: [usize; 5]) -> (usize, usize) {
    let [host, control, cell, paragraph, inner] = place;
    let Control::Table(outer) = &doc.document().sections[0].paragraphs[host].controls[control]
    else {
        unreachable!()
    };
    let Control::Table(table) = &outer.cells[cell].paragraphs[paragraph].controls[inner] else {
        unreachable!()
    };
    (table.cells.iter().enumerate())
        .map(|(index, cell)| (index, cell.paragraphs.len()))
        .max_by_key(|&(_, lines)| lines)
        .unwrap()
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
        let place = nested_table(&doc);
        let [host, control, cell, paragraph, inner] = place;
        let (long, lines) = long_cell(&doc, place);
        let path = |line: usize| [(control, cell, paragraph), (inner, long, line)];
        // The rows of an open document stay as high as they were at the start. Thus the test
        // starts with a table that fits.
        doc.delete_range_in_cell_by_path(0, host, &path(0), 20, 0, lines - 1, 5)
            .unwrap();
        let mut doc = with_short_heights(&doc, place);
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

/// The saved line has the height that the table declares, and the text needs more. The growth of
/// the table was counted twice, so the centered text went below the paper.
#[test]
fn a_nested_table_with_a_low_declared_height_counts_one_time() {
    let name = "samples/long-nested-tables/low-declared-height-87.hwp";
    let pages = pages(&open(name));
    let lines: Vec<usize> = (1..=30).chain(81..=87).collect();
    assert_eq!(pages, [lines]);
}

/// The rows of an open document keep their first height as a minimum, but not a row that was higher
/// than a page.
#[test]
fn a_deletion_in_a_row_higher_than_a_page_gives_the_pages_of_a_new_layout() {
    for name in ["inline-long-row-87", "floating-long-row-87"] {
        let mut doc = open(&format!("samples/long-nested-tables/{name}.hwp"));
        let before = pages(&doc);
        let snapshot = doc.save_snapshot_native();
        let place = nested_table(&doc);
        let [host, control, cell, paragraph, inner] = place;
        let (long, lines) = long_cell(&doc, place);
        let path = [(control, cell, paragraph), (inner, long, 0)];
        doc.delete_range_in_cell_by_path(0, host, &path, 20, 0, lines - 1, 5)
            .unwrap();
        let after = assert_new_layout(name, &mut doc);
        let mut shown = after.concat();
        shown.sort_unstable();
        let left: Vec<usize> = (1..=30).chain(81..=87).collect();
        assert_eq!(shown, left, "{name}");
        doc.restore_snapshot_native(snapshot).unwrap();
        assert_eq!(assert_new_layout(name, &mut doc), before, "{name}");
    }
}
