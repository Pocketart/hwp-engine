//! Compares the search for the pages of a cell position with a look at all pages.

use super::*;
use crate::model::control::Control;

fn open(name: &str) -> DocumentCore {
    let path = format!("{}/samples/{name}", env!("CARGO_MANIFEST_DIR"));
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// All pages of the section, in their order, without the record of the pages.
fn look_at_all_pages(
    core: &DocumentCore,
    section: usize,
    (para, control): (usize, usize),
    table: &Table,
    cell: &Cell,
    line: Option<(usize, usize, bool)>,
) -> Vec<u32> {
    let base = core.global_page_base_for_section(section);
    let mut found = Vec::new();
    for (page, content) in core.pagination[section].pages.iter().enumerate() {
        let has_it = content.column_contents.iter().any(|column| {
            column.items.iter().any(|item| match item {
                PageItem::Table {
                    para_index,
                    control_index,
                } => (*para_index, *control_index) == (para, control),
                PageItem::PartialTable {
                    para_index,
                    control_index,
                    ..
                } => {
                    (*para_index, *control_index) == (para, control)
                        && core.part_has_cell_line(table, cell, line, item)
                }
                _ => false,
            }) || column
                .wrap_around_paras
                .iter()
                .any(|beside| beside.table_para_index == para)
        });
        if has_it {
            found.push(base + page as u32);
        }
    }
    found
}

/// The lines of a cell: each paragraph if there are few, otherwise about 60 of them.
fn lines(cell: &Cell) -> Vec<Option<(usize, usize, bool)>> {
    let step = cell.paragraphs.len() / 60 + 1;
    let mut lines = vec![None];
    for (para, content) in cell.paragraphs.iter().enumerate().step_by(step) {
        for line in 0..content.line_segs.len().clamp(1, 4) {
            lines.extend([true, false].map(|start| Some((para, line, start))));
        }
        let last = content.line_segs.len().saturating_sub(1);
        lines.push(Some((para, last, false)));
    }
    lines
}

/// The numbers of positions, of positions that were found by a search, and of merged cells
/// that are on more than one page.
#[derive(Default, Debug)]
struct Seen {
    positions: usize,
    searched: usize,
    merged: usize,
}

fn compare(core: &DocumentCore, what: &str) -> Seen {
    let mut seen = Seen::default();
    for (section, content) in core.document.sections.iter().enumerate() {
        for (para, paragraph) in content.paragraphs.iter().enumerate() {
            for (control, kind) in paragraph.controls.iter().enumerate() {
                let Control::Table(table) = kind else {
                    continue;
                };
                let result = &core.pagination[section];
                let parts = result
                    .control_pages
                    .of(&result.pages)
                    .of_control(para, control)
                    .len();
                if parts < 2 {
                    continue;
                }
                for (index, cell) in table.cells.iter().enumerate() {
                    for line in lines(cell) {
                        let expected =
                            look_at_all_pages(core, section, (para, control), table, cell, line);
                        assert_eq!(
                            core.pages_of_cell_line(section, (para, control), table, cell, line),
                            expected,
                            "{what}: {section}/{para}/{control}, cell {index}, {line:?}"
                        );
                        seen.positions += 1;
                        seen.searched += usize::from(parts > FEW_PARTS);
                        seen.merged += usize::from(cell.row_span > 1 && expected.len() > 1);
                    }
                }
            }
        }
    }
    seen
}

#[test]
fn the_search_finds_the_pages_of_a_look_at_all_pages() {
    let mut merged = 0;
    for name in [
        "issue1949_giant_cell_nested_tables_perf.hwp",
        "issue10286/civil_petition_standard_table.hwp",
        "issue7336/stored_frame_page_larger_rowbreak.hwpx",
        "k-water-rfp-2024.hwp",
        "rowspan-band-fit/rowspan-band-fit.hwp",
    ] {
        let seen = compare(&open(name), name);
        eprintln!("{name}: {seen:?}");
        merged += seen.merged;
    }
    assert!(merged > 0, "no merged cell over two pages");
}

/// The largest cell of the first table over many pages, and one of its paragraphs with text.
fn giant(core: &DocumentCore) -> (usize, usize, usize, usize) {
    core.document.sections[0]
        .paragraphs
        .iter()
        .enumerate()
        .flat_map(|(para, paragraph)| {
            paragraph
                .controls
                .iter()
                .enumerate()
                .filter_map(move |(control, kind)| match kind {
                    Control::Table(table) => Some((para, control, table)),
                    _ => None,
                })
        })
        .flat_map(|(para, control, table)| {
            table
                .cells
                .iter()
                .enumerate()
                .map(move |(cell, content)| (para, control, cell, content.paragraphs.len()))
        })
        .max_by_key(|entry| entry.3)
        .map(|(para, control, cell, paragraphs)| {
            let Control::Table(table) =
                &core.document.sections[0].paragraphs[para].controls[control]
            else {
                unreachable!()
            };
            let text = (paragraphs / 2..paragraphs)
                .find(|&at| table.cells[cell].paragraphs[at].text.chars().count() > 3)
                .unwrap();
            (para, control, cell, text)
        })
        .unwrap()
}

#[test]
fn the_search_is_correct_after_edits_and_during_a_deferred_layout() {
    let name = "issue1949_giant_cell_nested_tables_perf.hwp";
    let mut core = open(name);
    let (para, control, cell, text) = giant(&core);
    compare(&core, "before the edit");
    let words = "가나다 라마바사 ".repeat(60);
    core.insert_text_in_cell_native(0, para, control, cell, text, 0, &words)
        .unwrap();
    compare(&core, "after an edit");
    core.insert_text_in_cell_native_deferred_pagination(0, para, control, cell, text, 0, &words)
        .unwrap();
    compare(&core, "before the layout");
    core.begin_deferred_pagination(4);
    for step in 0..3 {
        core.step_deferred_pagination(4);
        compare(&core, &format!("step {step} of the layout"));
    }
    core.flush_deferred_pagination();
    assert!(compare(&core, "after the layout").searched > 0);
}

#[test]
fn the_search_is_correct_in_viewport_mode() {
    let path = format!(
        "{}/samples/issue1949_giant_cell_nested_tables_perf.hwp",
        env!("CARGO_MANIFEST_DIR")
    );
    let bytes = std::fs::read(path).unwrap();
    let mut core = DocumentCore::from_bytes_for_viewport(&bytes, None).unwrap();
    let mut pages = std::collections::BTreeSet::new();
    for through in [2, 9, 30, 31, 80] {
        core.advance_viewport_layout(through, 50);
        compare(&core, &format!("through page {through}"));
        pages.insert(core.page_count());
    }
    core.finish_viewport_layout();
    pages.insert(core.page_count());
    assert!(pages.len() > 1, "the layout came in one step: {pages:?}");
    assert!(compare(&core, "after the layout").searched > 0);
}
