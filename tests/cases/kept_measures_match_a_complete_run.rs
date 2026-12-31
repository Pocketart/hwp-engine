//! A letter is laid out with what the last pass measured. Relational: the same changes made in a
//! second document, which forgets every measurement before each change, give the same pages.
//! The document is made here, so no coordinate of a printed page is pinned.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::{
    thread_line_widths_measured, thread_tables_measured, thread_tables_normalized, WorkCounters,
};
use rhwp::model::control::Control;
use rhwp::model::table::TablePageBreak;
use rhwp::DocumentCore;

type Path = Vec<(usize, usize, usize)>;

const WORDS: &str = "가나다 라마바사 아자차 카타파하 abc 12 ";
const PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0,
    0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 31, 0,
    5, 0, 1, 255, 137, 153, 61, 29, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
];

/// Paragraphs, notes, a list, and two tables of several pages with tables in tables in them.
/// Also returns the host paragraph and the path of every cell paragraph at the start.
fn document() -> (DocumentCore, Vec<(usize, Path)>) {
    let mut doc = DocumentCore::new_empty();
    doc.create_blank_document_native().unwrap();
    for para in 0..24 {
        let text = WORDS.repeat(1 + para * 5 % 7);
        doc.insert_text_native(0, para, 0, &text).unwrap();
        doc.split_paragraph_native(0, para, text.chars().count(), None)
            .unwrap();
    }
    for para in 4..9 {
        doc.apply_para_format_native(0, para, r#"{"headType":"Outline","paraLevel":0}"#)
            .unwrap();
    }
    for para in [3, 7, 20] {
        doc.insert_footnote_native(0, para, 2).unwrap();
    }
    let mut cells = Vec::new();
    for host in [18, 10] {
        doc.create_table_ex_native(0, host, 0, 6, 2, false, None, None)
            .unwrap();
        // The table can have moved to a paragraph of its own.
        let host = (host..host + 3)
            .find(|&para| doc.document().sections[0].paragraphs[para].controls.len() == 1)
            .unwrap();
        for cell in 0..12 {
            fill(&mut doc, host, vec![(0, cell, 0)], cell, 0, &mut cells);
        }
    }
    // The second table was put before the first one.
    let hosts: Vec<usize> = (0..doc.document().sections[0].paragraphs.len())
        .filter(|&para| {
            doc.document().sections[0].paragraphs[para]
                .controls
                .iter()
                .any(|control| matches!(control, Control::Table(_)))
        })
        .collect();
    assert_eq!(hosts.len(), 2);
    // Cut at the end of a page, one within a row and one between rows.
    let mut model = doc.document().clone();
    for (&host, cut) in hosts
        .iter()
        .zip([TablePageBreak::RowBreak, TablePageBreak::CellBreak])
    {
        for control in &mut model.sections[0].paragraphs[host].controls {
            if let Control::Table(table) = control {
                table.page_break = cut;
            }
        }
    }
    doc.set_document(model);
    let first = cells[0].0;
    for (host, _) in &mut cells {
        *host = if *host == first { hosts[1] } else { hosts[0] };
    }
    (doc, cells)
}

fn fill(
    doc: &mut DocumentCore,
    host: usize,
    path: Path,
    number: usize,
    depth: usize,
    cells: &mut Vec<(usize, Path)>,
) {
    let text = WORDS.repeat(1 + number * 5 % 7);
    doc.insert_text_in_cell_by_path(0, host, &path, 0, &text)
        .unwrap();
    cells.push((host, path.clone()));
    if depth < 2 && number % 4 == 1 {
        doc.create_table_in_cell_by_path_native(0, host, &path, 0, 2, 2, None, None, true)
            .unwrap();
        for cell in 0..4 {
            let mut inner = path.clone();
            inner.push((0, cell, 0));
            fill(doc, host, inner, number + cell, depth + 1, cells);
        }
    }
}

struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % end.max(1)
    }
}

/// One change, described so that both documents make the same one. False: it was refused.
fn change(
    doc: &mut DocumentCore,
    random: &mut Random,
    cells: &[(usize, Path)],
    snapshot: u32,
) -> (String, bool) {
    let paragraphs = &doc.document().sections[0].paragraphs;
    let para = random.below(paragraphs.len());
    let end = paragraphs[para].text.chars().count();
    let at = random.below(end + 1);
    let word = ["가", "a ", WORDS][random.below(3)];
    let (host, path) = &cells[random.below(cells.len())];
    let kind = random.below(40);
    let done = match kind {
        0..=9 => doc.insert_text_native(0, para, at, word).is_ok(),
        10..=22 => doc
            .insert_text_in_cell_by_path(0, *host, path, 0, word)
            .is_ok(),
        23..=25 => doc
            .delete_text_in_cell_by_path(0, *host, path, 0, 1)
            .is_ok(),
        26..=27 => at < end && doc.delete_text_native(0, para, at, 1).is_ok(),
        28..=29 => doc.split_paragraph_native(0, para, at, None).is_ok(),
        30 => para > 0 && doc.merge_paragraph_native(0, para).is_ok(),
        31..=32 => doc
            .insert_table_row_native(0, *host, 0, 0, at % 2 == 0)
            .is_ok(),
        33 => doc.delete_table_row_native(0, *host, 0, 0).is_ok(),
        34 => doc.insert_footnote_native(0, para, at).is_ok(),
        35 => doc.insert_page_break_native(0, para, at).is_ok(),
        36 => doc
            .set_column_def_native(0, 1 + (at % 2) as u16, 0, true, 1000)
            .is_ok(),
        37 => doc
            .insert_picture_native(
                0,
                para,
                at,
                &[],
                PNG,
                9000,
                6000,
                1,
                1,
                "png",
                "",
                None,
                None,
            )
            .is_ok(),
        _ => doc.restore_snapshot_native(snapshot).is_ok(),
    };
    (format!("{kind} at {para}:{at}, {host} {path:?}"), done)
}

fn pages(doc: &DocumentCore) -> Vec<String> {
    (0..doc.page_count())
        .map(|page| doc.get_page_layer_tree_native(page).unwrap())
        .collect()
}

fn a_series_of_changes_gives_the_pages_of_a_complete_run(seed: u64) {
    let (mut kept, cells) = document();
    let (mut complete, _) = document();
    assert!(kept.page_count() > 1, "{}", kept.page_count());
    let snapshots = (kept.save_snapshot_native(), complete.save_snapshot_native());
    let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    for step in 0..20 {
        let mut same = Random(random.0);
        let change_kept = change(&mut kept, &mut random, &cells, snapshots.0);
        complete.clear_render_caches();
        let change_complete = change(&mut complete, &mut same, &cells, snapshots.1);
        assert_eq!(change_kept, change_complete);
        assert!(
            kept.dump_page_items(None) == complete.dump_page_items(None)
                && pages(&kept) == pages(&complete),
            "seed {seed}, step {step}: other pages after change {}",
            change_kept.0
        );
    }
}

#[test]
fn the_first_series_of_changes_gives_the_pages_of_a_complete_run() {
    a_series_of_changes_gives_the_pages_of_a_complete_run(1);
}

#[test]
fn the_second_series_of_changes_gives_the_pages_of_a_complete_run() {
    a_series_of_changes_gives_the_pages_of_a_complete_run(2);
}

#[test]
fn the_third_series_of_changes_gives_the_pages_of_a_complete_run() {
    a_series_of_changes_gives_the_pages_of_a_complete_run(3);
}

#[test]
fn the_fourth_series_of_changes_gives_the_pages_of_a_complete_run() {
    a_series_of_changes_gives_the_pages_of_a_complete_run(4);
}

/// A cell of some 2,500 paragraphs with tables in it, over many pages.
fn giant_cell() -> DocumentCore {
    let bytes = std::fs::read("samples/issue1949_giant_cell_nested_tables_perf.hwpx").unwrap();
    DocumentCore::from_bytes(&bytes).unwrap()
}

/// What `work` counts for a letter at the end of the text, with kept measures and without.
fn letter_after_the_table(work: impl Fn(&mut DocumentCore) -> u64) -> (u64, u64) {
    let mut doc = giant_cell();
    let last = doc.document().sections[0].paragraphs.len() - 1;
    // The first change also turns the stored lines of the paragraph into new ones.
    doc.insert_text_native(0, last, 0, "가").unwrap();
    doc.render_page_svg_native(5).unwrap();
    let kept = work(&mut doc);
    doc.clear_render_caches();
    let complete = work(&mut doc);
    eprintln!("work for a letter: {kept}, in a complete run: {complete}");
    (kept, complete)
}

fn cell_paragraphs(work: impl FnOnce()) -> u64 {
    let before = WorkCounters::current();
    work();
    WorkCounters::current().since(before).cell_unit_paragraphs
}

#[test]
fn a_letter_does_not_measure_the_other_tables_again() {
    let (kept, complete) = letter_after_the_table(|doc| {
        let last = doc.document().sections[0].paragraphs.len() - 1;
        cell_paragraphs(|| {
            doc.insert_text_native(0, last, 0, "가").unwrap();
        })
    });
    assert!(complete >= 2507);
    assert!(kept < 100, "{kept} of {complete}");
}

#[test]
fn drawing_a_page_uses_what_the_pass_has_measured() {
    let (kept, _) = letter_after_the_table(|doc| {
        let last = doc.document().sections[0].paragraphs.len() - 1;
        doc.insert_text_native(0, last, 0, "가").unwrap();
        cell_paragraphs(|| {
            doc.render_page_svg_native(5).unwrap();
        })
    });
    assert!(kept < 100, "{kept}");
}

#[test]
fn a_letter_in_a_cell_does_not_measure_its_other_lines_again() {
    let mut doc = giant_cell();
    let mut letter = || {
        let before = thread_line_widths_measured();
        doc.insert_text_in_cell_native(0, 0, 2, 2, 5, 130, "1")
            .unwrap();
        doc.render_page_svg_native(5).unwrap();
        thread_line_widths_measured() - before
    };
    letter();
    let kept = letter();
    eprintln!("lines measured for a letter in the cell: {kept}");
    assert!(kept < 100, "{kept}");
}

#[test]
fn a_letter_does_not_normalize_the_other_tables_again() {
    let (kept, complete) = letter_after_the_table(|doc| {
        let last = doc.document().sections[0].paragraphs.len() - 1;
        let before = thread_tables_normalized();
        doc.insert_text_native(0, last, 0, "가").unwrap();
        thread_tables_normalized() - before
    });
    assert!(complete > 0);
    assert_eq!(kept, 0);
}

#[test]
fn a_new_row_does_not_measure_the_other_tables_again() {
    let (mut doc, cells) = document();
    let row = |doc: &mut DocumentCore| {
        let before = thread_tables_measured();
        doc.insert_table_row_native(0, cells[0].0, 0, 0, true)
            .unwrap();
        thread_tables_measured() - before
    };
    row(&mut doc);
    // Letters elsewhere are laid out without asking for the other tables.
    for _ in 0..3 {
        doc.insert_text_native(0, 0, 0, "가").unwrap();
    }
    let kept = row(&mut doc);
    doc.clear_render_caches();
    let complete = row(&mut doc);
    eprintln!("tables measured for a row: {kept}, in a complete run: {complete}");
    assert!(kept < complete, "{kept} of {complete}");
}
