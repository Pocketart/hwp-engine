//! After an edit that moves lines, the layout stops where a page starts as before. The engine takes
//! the pages after it from the last layout, and they are the pages of a full layout.
#![cfg(not(target_arch = "wasm32"))]

use random_edits::{full, is_same, page};
use rhwp::diagnostics::perf_counters::WorkCounters;
use rhwp::model::page::BindingMethod;
use rhwp::DocumentCore;

#[path = "../../measure/random_edits.rs"]
#[allow(dead_code)]
mod random_edits;

const BOLD: &str = r#"{"bold":true}"#;

struct Open {
    doc: DocumentCore,
    path: &'static str,
    section: usize,
    paragraph: usize,
}

impl Open {
    /// In the middle of the longest section. The first edit keeps the points where the next one
    /// can start and stop.
    fn new(path: &'static str) -> Self {
        let mut doc = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap();
        let sections = &doc.document().sections;
        let section = (0..sections.len())
            .max_by_key(|&index| sections[index].paragraphs.len())
            .unwrap();
        let paragraphs = &sections[section].paragraphs;
        let paragraph = (paragraphs.len() / 2..paragraphs.len())
            .find(|&index| {
                let paragraph = &paragraphs[index];
                paragraph.controls.is_empty() && paragraph.text.chars().count() > 12
            })
            .unwrap();
        doc.apply_char_format_native(section, paragraph, 1, 3, BOLD)
            .unwrap();
        Self {
            doc,
            path,
            section,
            paragraph,
        }
    }

    /// The number of paragraphs that this edit lays out again.
    fn work(&mut self, edit: impl FnOnce(&mut DocumentCore, usize, usize)) -> u64 {
        let before = WorkCounters::current();
        edit(&mut self.doc, self.section, self.paragraph);
        WorkCounters::current().since(before).typeset_paragraphs
    }

    /// Compares every page, because one wrong page can be anywhere after the edit.
    #[track_caller]
    fn assert_pages_of_a_full_layout(&self, after: &str) {
        let all = full(&self.doc);
        assert_eq!(
            self.doc.page_count(),
            all.page_count(),
            "{} after {after}",
            self.path
        );
        for number in 0..all.page_count() {
            assert!(
                is_same(&page(&self.doc, number), &page(&all, number)),
                "{}: page {number} after {after}",
                self.path
            );
        }
    }
}

/// Makes each edit that moves lines, and compares the pages. `most` is the largest number of
/// paragraphs that a Return, a join or a format can lay out.
fn edits(path: &'static str, most: u64) {
    let mut open = Open::new(path);
    let check = |name: &str, work: u64, open: &mut Open| {
        assert!(work <= most, "{path}: {name} laid out {work} paragraphs");
        open.assert_pages_of_a_full_layout(name);
    };
    let work = open.work(|doc, s, p| {
        doc.split_paragraph_native(s, p, 4, None).unwrap();
    });
    check("Return", work, &mut open);
    let work = open.work(|doc, s, p| {
        doc.merge_paragraph_native(s, p + 1).unwrap();
    });
    check("join", work, &mut open);
    let work = open.work(|doc, s, p| {
        let larger = r#"{"fontSize":2000}"#;
        doc.apply_char_format_native(s, p, 0, 12, larger).unwrap();
    });
    check("format", work, &mut open);

    let before = open.doc.save_snapshot_native();
    let (s, p) = (open.section, open.paragraph);
    let first = p / 2;
    let last = &open.doc.document().sections[s].paragraphs[first + 10];
    let end = last.text.chars().count();
    open.doc
        .copy_selection_native(s, first, 0, first + 10, end)
        .unwrap();
    open.doc.paste_internal_native(s, p, 2).unwrap();
    open.assert_pages_of_a_full_layout("paste");
    open.doc.restore_snapshot_native(before).unwrap();
    open.assert_pages_of_a_full_layout("undo");
}

/// 2,960 paragraphs and 252 pages.
#[test]
fn in_the_middle_of_a_long_plan() {
    // A new line moves the text of about 20 pages, up to one that has space for it.
    edits("samples/issue10455/cheonan-waste-plan-full-252p.hwp", 260);
}

/// 1,197 paragraphs and 173 pages.
#[test]
fn in_the_middle_of_a_long_report() {
    edits("samples/issue10486/cheongju-taxi-report-173p.hwp", 100);
}

/// 838 paragraphs. The layout reads a normalized copy of them.
#[test]
fn in_a_normalized_copy() {
    edits("samples/76076_regulatory_analysis.hwp", 100);
}

/// Each second page can have its larger margin on the other side. If the edit adds one page, all
/// pages after it change.
#[test]
fn one_more_page_changes_the_sides_of_mirrored_margins() {
    let path = "samples/issue10455/cheonan-waste-plan-full-252p.hwp";
    let work = [BindingMethod::SingleSided, BindingMethod::DuplexSided].map(|binding| {
        let mut open = Open::new(path);
        let page_def = &mut open.doc.document_mut().sections[open.section]
            .section_def
            .page_def;
        page_def.binding = binding;
        page_def.margin_left += 2000;
        page_def.margin_right -= 2000;
        open.doc.lay_out_all_sections_again();
        let pages = open.doc.page_count();
        let work = loop {
            let work = open.work(|doc, s, p| {
                doc.split_paragraph_native(s, p, 4, None).unwrap();
            });
            if open.doc.page_count() == pages + 1 {
                break work;
            }
        };
        open.assert_pages_of_a_full_layout("one more page");
        work
    });
    println!("{work:?}");
    assert!(work[0] < 400 && work[1] > 1400, "{work:?}");
}

/// The endnotes come after the last paragraph and count from there, so each edit lays out all
/// pages after it.
#[test]
fn a_section_with_endnotes_lays_out_all_pages_after_the_edit() {
    let mut open = Open::new("samples/3-09월_교육_통합_2022.hwp");
    let after = open.doc.document().sections[open.section].paragraphs.len() - open.paragraph;
    let work = open.work(|doc, s, p| {
        doc.split_paragraph_native(s, p, 4, None).unwrap();
    });
    assert!(work >= after as u64, "{work} of {after} paragraphs");
    open.assert_pages_of_a_full_layout("Return");
}
