//! After an edit the layout keeps the pages before it. Random edits with a fixed seed compare all
//! pages with a full layout of the same document after each edit.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::WorkCounters;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;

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

fn full(doc: &DocumentCore) -> DocumentCore {
    let mut out = DocumentCore::new_empty();
    out.set_document(doc.document().clone());
    out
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

fn letters(doc: &DocumentCore, section: usize, paragraph: usize) -> usize {
    let paragraph = &doc.document().sections[section].paragraphs[paragraph];
    paragraph.text.chars().count()
}

fn is_plain(doc: &DocumentCore, section: usize, paragraph: usize) -> bool {
    let paragraph = &doc.document().sections[section].paragraphs[paragraph];
    paragraph.controls.is_empty() && paragraph.text.chars().count() > 1
}

/// A Return, a join, text that wraps, or less text. Returns what it did.
fn edit(doc: &mut DocumentCore, random: &mut Random) -> String {
    loop {
        let section = random.below(doc.document().sections.len());
        let count = doc.document().sections[section].paragraphs.len();
        let paragraph = random.below(count);
        if !is_plain(doc, section, paragraph) {
            continue;
        }
        let length = letters(doc, section, paragraph);
        let at = random.below(length);
        let place = format!("section {section}, paragraph {paragraph}, letter {at}");
        match random.below(4) {
            0 => {
                doc.split_paragraph_native(section, paragraph, at, None)
                    .unwrap();
                return format!("Return at {place}");
            }
            1 if paragraph > 0 && is_plain(doc, section, paragraph - 1) => {
                doc.merge_paragraph_native(section, paragraph).unwrap();
                return format!("join at {place}");
            }
            2 => {
                doc.insert_text_native(section, paragraph, at, &"가나다 라마바 ".repeat(8))
                    .unwrap();
                return format!("text at {place}");
            }
            3 => {
                doc.delete_text_native(section, paragraph, at, (length - at).min(40))
                    .unwrap();
                return format!("less text at {place}");
            }
            _ => {}
        }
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
        // A fault can also need more than one edit.
        if step % 3 != 0 {
            continue;
        }
        let (now, all) = (pages(&doc), pages(&full(&doc)));
        let other: Vec<usize> = (0..now.len().max(all.len()))
            .filter(|&page| now.get(page) != all.get(page))
            .collect();
        assert!(
            other.is_empty(),
            "{path}: other pages {other:?} after {history:#?}"
        );
        history.clear();
    }
    done as f64 / all as f64
}

/// Sections and columns.
#[test]
fn random_edits_in_an_exam_give_the_pages_of_a_full_layout() {
    let share = random_edits("samples/exam_kor.hwp", 18);
    assert!(share < 0.38, "{share:.3} of the paragraphs");
}

/// Long sections with tables and pictures.
#[test]
fn random_edits_in_a_report_give_the_pages_of_a_full_layout() {
    let share = random_edits("samples/k-water-rfp-2024.hwp", 18);
    assert!(share < 0.48, "{share:.3} of the paragraphs");
}

/// The layout reads a normalized copy.
#[test]
fn random_edits_in_a_normalized_copy_give_the_pages_of_a_full_layout() {
    random_edits("samples/86712_regulatory_analysis.hwp", 12);
}

/// Footnotes, endnotes, and a saved layout in which no paragraph is a safe start.
#[test]
fn random_edits_near_notes_give_the_pages_of_a_full_layout() {
    for path in [
        "samples/footnote-01.hwp",
        "samples/endnote-01.hwp",
        "samples/hwpx/footnote-01.hwpx",
    ] {
        random_edits(path, 12);
    }
}

#[test]
fn a_return_lays_out_only_the_pages_near_it() {
    let mut doc = open("samples/issue10455/cheonan-waste-plan-full-252p.hwp");
    let sections = &doc.document().sections;
    let section = (0..sections.len())
        .max_by_key(|&index| sections[index].paragraphs.len())
        .unwrap();
    let count = sections[section].paragraphs.len();
    let mut share_at = |tenth: usize| {
        let paragraph = (count * tenth / 10..count)
            .find(|&paragraph| is_plain(&doc, section, paragraph))
            .unwrap();
        let before = WorkCounters::current();
        doc.split_paragraph_native(section, paragraph, 1, None)
            .unwrap();
        WorkCounters::current().since(before).typeset_paragraphs as f64 / count as f64
    };
    // The first edit after the start keeps the places where the next one can start.
    share_at(5);
    assert!(share_at(9) < 0.2);
    // The new line moves the text of each page up to one that has space for it. In this document, these are about 20 pages.
    assert!(share_at(1) < 0.12, "the pages after an early edit stay");
    assert!(share_at(9) < 0.2, "an early edit keeps later places");
}
