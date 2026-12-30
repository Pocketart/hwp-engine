//! After an edit in a table, the layout starts again near this table. Random edits with a fixed seed
//! compare all pages with a full layout of the same document.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::WorkCounters;
use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;

type Path = Vec<(usize, usize, usize)>;

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// Each box of a page, and each text.
fn boxes(node: &RenderNode, out: &mut String) {
    use std::fmt::Write;
    let b = &node.bbox;
    let kind = std::mem::discriminant(&node.node_type);
    write!(out, "{kind:?} {} {} {} {}", b.x, b.y, b.width, b.height).unwrap();
    if let RenderNodeType::TextRun(run) = &node.node_type {
        out.push_str(&run.text);
    }
    out.push('\n');
    for child in &node.children {
        boxes(child, out);
    }
}

fn pages(doc: &DocumentCore) -> Vec<String> {
    (0..doc.page_count())
        .map(|page| {
            let mut out = String::new();
            boxes(&doc.build_page_render_tree(page).unwrap().root, &mut out);
            out
        })
        .collect()
}

struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % end as u64) as usize
    }
}

fn is_plain(paragraph: &Paragraph) -> bool {
    paragraph.controls.is_empty() && paragraph.text.chars().count() > 1
}

/// A text paragraph in a cell of this paragraph, or in a table in the cell. Also says if the
/// paragraph before it is text, and the number of letters.
fn text_in_table(paragraph: &Paragraph, random: &mut Random) -> Option<(Path, bool, usize)> {
    let tables = || {
        (paragraph.controls.iter().enumerate()).filter_map(|(index, control)| match control {
            Control::Table(table) if !table.cells.is_empty() => Some((index, table)),
            _ => None,
        })
    };
    let (control, table) = tables().nth(random.below(tables().count().max(1)))?;
    let cell = random.below(table.cells.len());
    let paragraphs = &table.cells[cell].paragraphs;
    let index = random.below(paragraphs.len().max(1));
    let text = paragraphs.get(index)?;
    if is_plain(text) {
        let before = index > 0 && is_plain(&paragraphs[index - 1]);
        let letters = text.text.chars().count();
        return Some((vec![(control, cell, index)], before, letters));
    }
    let (mut path, before, letters) = text_in_table(text, random)?;
    path.insert(0, (control, cell, index));
    Some((path, before, letters))
}

/// A Return, a join, text that wraps, or less text in a cell. Returns what it did.
fn edit(doc: &mut DocumentCore, random: &mut Random) -> String {
    loop {
        let section = random.below(doc.document().sections.len());
        let paragraphs = &doc.document().sections[section].paragraphs;
        let host = random.below(paragraphs.len());
        let Some((path, joins, letters)) = text_in_table(&paragraphs[host], random) else {
            continue;
        };
        let at = random.below(letters);
        let place = format!("section {section}, paragraph {host}, cell {path:?}, letter {at}");
        let flat = (path.len() == 1).then_some(path[0]);
        match (random.below(4), flat) {
            (0, Some((control, cell, inner))) => {
                doc.split_paragraph_in_cell_native(section, host, control, cell, inner, at, None)
                    .unwrap();
            }
            (0, None) => {
                doc.split_paragraph_in_cell_by_path(section, host, &path, at, None)
                    .unwrap();
            }
            (1, Some((control, cell, inner))) if joins => {
                doc.merge_paragraph_in_cell_native(section, host, control, cell, inner)
                    .unwrap();
            }
            (1, None) if joins => {
                doc.merge_paragraph_in_cell_by_path(section, host, &path)
                    .unwrap();
            }
            (2, Some((control, cell, inner))) => {
                let text = "가나다 라마바 ".repeat(8);
                doc.insert_text_in_cell_native(section, host, control, cell, inner, at, &text)
                    .unwrap();
            }
            (3, Some((control, cell, inner))) => {
                let count = (letters - at).min(40);
                doc.delete_text_in_cell_native(section, host, control, cell, inner, at, count)
                    .unwrap();
            }
            _ => continue,
        }
        return place;
    }
}

/// Returns the share of the paragraphs that the edits laid out again.
fn random_edits(path: &str, edits: usize) -> f64 {
    let mut doc = open(path);
    let mut random = Random(0x5eed_2026);
    let (mut done, mut all) = (0, 0);
    let mut history = Vec::new();
    for step in 1..=edits {
        let before = WorkCounters::current();
        history.push(edit(&mut doc, &mut random));
        done += WorkCounters::current().since(before).typeset_paragraphs;
        let sections = &doc.document().sections;
        all += sections.iter().map(|s| s.paragraphs.len()).sum::<usize>();
        if step % 3 != 0 {
            continue;
        }
        let kept = pages(&doc);
        doc.lay_out_all_sections_again();
        let new = pages(&doc);
        let other: Vec<usize> = (0..kept.len().max(new.len()))
            .filter(|&page| kept.get(page) != new.get(page))
            .collect();
        assert!(
            other.is_empty(),
            "{path}: other pages {other:?} after {history:#?}"
        );
        history.clear();
    }
    done as f64 / all as f64
}

#[test]
fn random_edits_in_tables_give_the_pages_of_a_full_layout() {
    for path in [
        "samples/k-water-rfp-2024.hwp",
        "samples/86712_regulatory_analysis.hwp",
        "samples/exam_social.hwp",
    ] {
        random_edits(path, 18);
    }
}

/// One table with 115 pages, with tables in its cell. All its pages are new after each edit.
#[test]
fn random_edits_in_a_giant_cell_give_the_pages_of_a_full_layout() {
    random_edits("samples/issue1949_giant_cell_nested_tables_perf.hwp", 6);
}

#[test]
fn a_return_in_a_table_near_the_end_lays_out_only_the_end() {
    let mut doc = open("samples/issue10455/cheonan-waste-plan-full-252p.hwp");
    let sections = &doc.document().sections;
    let section = (0..sections.len())
        .max_by_key(|&index| sections[index].paragraphs.len())
        .unwrap();
    let count = sections[section].paragraphs.len();
    let mut share_at = |tenth: usize| {
        let paragraphs = &doc.document().sections[section].paragraphs;
        let (host, control, cell) = (count * tenth / 10..count)
            .find_map(|host| {
                let controls = paragraphs[host].controls.iter().enumerate();
                controls.into_iter().find_map(|(control, object)| {
                    let Control::Table(table) = object else {
                        return None;
                    };
                    let cell = (table.cells.iter()).position(|cell| is_plain(&cell.paragraphs[0]));
                    Some((host, control, cell?))
                })
            })
            .unwrap();
        let before = WorkCounters::current();
        doc.split_paragraph_in_cell_native(section, host, control, cell, 0, 1, None)
            .unwrap();
        WorkCounters::current().since(before).typeset_paragraphs as f64 / count as f64
    };
    // The first edit after the start keeps the places where the next one can start.
    share_at(5);
    let share = share_at(9);
    assert!(share < 0.2, "{share:.3} of the paragraphs");
}
