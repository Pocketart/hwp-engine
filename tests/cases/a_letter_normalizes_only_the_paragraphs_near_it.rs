//! After an edit, only the paragraphs near it go through the steps for the normalized copy. Random
//! edits with a fixed seed compare the kept copy with a new copy of the full document.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::{thread_paragraphs_normalized, thread_tables_measured};
use rhwp::model::control::Control;
use rhwp::wasm_api::HwpDocument;
use rhwp::DocumentCore;

mod another_program {
    include!("../common/another_program.rs");
}

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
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

fn is_plain(doc: &DocumentCore, section: usize, paragraph: usize) -> bool {
    let paragraph = &doc.document().sections[section].paragraphs[paragraph];
    paragraph.controls.is_empty() && paragraph.text.chars().count() > 1
}

/// A letter, less text, a Return, a join or a letter in a cell. Returns the section and what it did.
fn edit(doc: &mut DocumentCore, random: &mut Random) -> (usize, String) {
    loop {
        let section = random.below(doc.document().sections.len());
        let paragraph = random.below(doc.document().sections[section].paragraphs.len());
        let place = format!("section {section}, paragraph {paragraph}");
        let source = &doc.document().sections[section].paragraphs[paragraph];
        let table = (source.controls.iter()).position(
            |control| matches!(control, Control::Table(table) if !table.cells.is_empty()),
        );
        if let Some(control) = table {
            if random.below(4) == 0 {
                doc.insert_text_in_cell_native(section, paragraph, control, 0, 0, 0, "가")
                    .unwrap();
                return (section, format!("a letter in a cell, {place}"));
            }
        }
        if !is_plain(doc, section, paragraph) {
            continue;
        }
        let source = &doc.document().sections[section].paragraphs[paragraph];
        let length = source.text.chars().count();
        let at = random.below(length);
        match random.below(5) {
            0 | 1 => {
                doc.insert_text_native(section, paragraph, at, "가")
                    .unwrap();
                return (section, format!("a letter at {at}, {place}"));
            }
            2 => {
                doc.delete_text_native(section, paragraph, at, (length - at).min(40))
                    .unwrap();
                return (section, format!("less text at {at}, {place}"));
            }
            3 => {
                doc.split_paragraph_native(section, paragraph, at, None)
                    .unwrap();
                return (section, format!("a Return at {at}, {place}"));
            }
            4 if paragraph > 0 && is_plain(doc, section, paragraph - 1) => {
                doc.merge_paragraph_native(section, paragraph).unwrap();
                return (section, format!("a join, {place}"));
            }
            _ => {}
        }
    }
}

/// Returns the share of the paragraphs that went through the steps, and the number of copies.
fn random_edits(path: &str, seed: u64, edits: usize) -> (f64, usize) {
    let mut doc = open(path);
    let mut random = Random(seed);
    let (mut done, mut all, mut copies) = (0, 0, 0);
    // The first copy of a section is from before the end of the opening, so the test starts with
    // the first edit of each section.
    let mut compared = vec![false; doc.document().sections.len()];
    let mut history = Vec::new();
    for step in 0..edits {
        let before = thread_paragraphs_normalized();
        let (section, what) = edit(&mut doc, &mut random);
        compared[section] = true;
        history.push(what);
        done += thread_paragraphs_normalized() - before;
        let sections = &doc.document().sections;
        all += sections.iter().map(|s| s.paragraphs.len()).sum::<usize>();
        // Faults of more than one edit must add up, so not each edit makes a new copy.
        if step % 3 != 2 {
            continue;
        }
        let kept = doc.normalized_copies();
        doc.normalize_all_sections_again();
        let new = doc.normalized_copies();
        for (section, (kept, new)) in kept.iter().zip(&new).enumerate() {
            if !std::mem::replace(&mut compared[section], true) {
                continue;
            }
            copies += usize::from(new.is_some());
            let lengths = (kept.as_ref().map(Vec::len), new.as_ref().map(Vec::len));
            assert_eq!(lengths.0, lengths.1, "{path} {section}: {history:#?}");
            let (Some(kept), Some(new)) = (kept, new) else {
                continue;
            };
            let other: Vec<usize> = (0..new.len()).filter(|&i| kept[i] != new[i]).collect();
            assert!(
                other.is_empty(),
                "{path}: paragraphs {other:?} of section {section} are different: {history:#?}"
            );
        }
        history.clear();
    }
    (done as f64 / all as f64, copies)
}

/// The sections of these documents have a normalized copy, and each has it for other reasons.
#[test]
fn the_kept_copy_is_the_copy_of_the_full_document() {
    for path in [
        "samples/[2027] 온새미로 1 본교재.hwp",
        "samples/hwpx/issue2019_floating_form_74312.hwpx",
        "samples/issue7536/7536-edited.hwpx",
        "samples/issue1510_coanchored_float_tables.hwp",
        // In these, a step moves the lines of the paragraphs after an edit.
        "samples/issue7535/g3_05.hwpx",
        "samples/issue7536/g3.hwpx",
        "samples/issue5590_per_row_column_widths.hwpx",
    ] {
        let (_, copies) = random_edits(path, 0x5eed_2026, 60);
        assert!(
            copies > 0,
            "{path} has no copy, so this test compares nothing"
        );
    }
}

/// A Return in a numbered paragraph gives new numbers to the text of a later table and to the next
/// section. The steps run only near the Return, so the copies of both need their own repair.
#[test]
fn the_kept_copy_has_the_new_numbers_of_later_paragraphs() {
    let bytes = std::fs::read("samples/[2027] 온새미로 1 본교재.hwp").unwrap();
    let mut doc = HwpDocument::from_bytes(&bytes).unwrap();
    let plain = |doc: &DocumentCore, section: usize| {
        let count = doc.document().sections[section].paragraphs.len();
        (0..count)
            .find(|&paragraph| is_plain(doc, section, paragraph))
            .unwrap()
    };
    let (first, next) = (plain(&doc, 1), plain(&doc, 2));
    let paragraphs = &doc.document().sections[1].paragraphs;
    let (host, control) = (paragraphs.iter().enumerate().rev())
        .find_map(|(index, paragraph)| {
            let table = |c: &Control| matches!(c, Control::Table(_));
            Some((index, paragraph.controls.iter().position(table)?))
        })
        .unwrap();
    let list =
        doc.create_numbering(r#"{"levelFormats":["^1."],"numberFormats":[0],"startNumber":1}"#);
    let format = format!(r#"{{"headType":"Number","paraLevel":0,"numberingId":{list}}}"#);
    doc.apply_para_format_native(1, first, &format).unwrap();
    doc.apply_para_format_in_cell_native(1, host, control, 0, 0, &format)
        .unwrap();
    doc.apply_para_format_native(2, next, &format).unwrap();
    // A format turns the rules for the saved layout off, and these sections then need no copy.
    // Our own part of the file keeps this, so the test reads the file as another program does.
    let saved = another_program::without_our_part(doc.export_hwp_with_adapter_snapshot().unwrap());
    let mut doc = HwpDocument::from_bytes(&saved).unwrap();
    // The first edit makes the full copy again. The next one makes only a part.
    doc.split_paragraph_native(1, first, 1, None).unwrap();
    doc.split_paragraph_native(1, first, 1, None).unwrap();

    let sections = &doc.document().sections;
    let Control::Table(table) = &sections[1].paragraphs[host + 2].controls[control] else {
        panic!("the table moved")
    };
    let in_table = &table.cells[0].paragraphs[0];
    assert_eq!(in_table.numbering_marker.text(), Some("4."));
    let in_next = &sections[2].paragraphs[next];
    assert_eq!(in_next.numbering_marker.text(), Some("5."));
    let kept = doc.normalized_copies();
    doc.normalize_all_sections_again();
    let new = doc.normalized_copies();
    for (section, paragraph) in [(1, host + 2), (2, next)] {
        let (kept, new) = (kept[section].as_ref(), new[section].as_ref());
        assert_eq!(
            kept.unwrap()[paragraph],
            new.unwrap()[paragraph],
            "the copy of paragraph {paragraph} of section {section} has its old number"
        );
    }
}

#[test]
fn an_edit_normalizes_a_small_part_of_a_long_document() {
    for path in [
        "samples/86712_regulatory_analysis.hwp",
        "samples/exam_kor.hwp",
    ] {
        let (share, _) = random_edits(path, 0x5eed_2026, 30);
        assert!(share < 0.4, "{path}: {share:.3} of the paragraphs");
    }
}

/// The other sections keep the rules for the saved layout and need no copy. An edit does not ask
/// this again for them.
#[test]
fn a_letter_in_one_section_leaves_the_other_sections_alone() {
    let mut doc = open("samples/exam_kor.hwp");
    let sections = &doc.document().sections;
    let (section, paragraph) = (1, 40);
    let edited = sections[section].paragraphs.len();
    let all: usize = sections
        .iter()
        .map(|section| section.paragraphs.len())
        .sum();
    assert!(edited * 5 < all);
    for letter in 0..4 {
        let before = thread_paragraphs_normalized();
        doc.insert_text_in_cell_native(section, paragraph, 0, 2, 0, 1, "가")
            .unwrap();
        let count = thread_paragraphs_normalized() - before;
        // The first edit makes everything ready for the next ones.
        assert!(letter == 0 || count <= edited as u64, "{count} paragraphs");
    }
    let kept = doc.normalized_copies();
    doc.normalize_all_sections_again();
    assert_eq!(kept, doc.normalized_copies());
}

/// Most paragraphs of this document have no saved lines. The lines of the others do not start again
/// on each page, so no saved line shows where the steps can start or stop.
#[test]
fn an_edit_normalizes_few_paragraphs_without_saved_lines() {
    let mut doc = open("samples/76076_regulatory_analysis.hwp");
    let count = doc.document().sections[0].paragraphs.len();
    let middle = (count / 2..count)
        .find(|&paragraph| is_plain(&doc, 0, paragraph))
        .unwrap();
    // The first edit makes everything ready for the next ones.
    doc.insert_text_native(0, middle, 1, "가").unwrap();
    let before = doc.save_snapshot_native();
    let edits: [(&str, &dyn Fn(&mut DocumentCore)); 4] = [
        ("Return", &|doc| {
            doc.split_paragraph_native(0, middle, 1, None).unwrap();
        }),
        ("join", &|doc| {
            doc.merge_paragraph_native(0, middle + 1).unwrap();
        }),
        ("format", &|doc| {
            let larger = r#"{"fontSize":2000}"#;
            doc.apply_char_format_native(0, middle, 0, 1, larger)
                .unwrap();
        }),
        ("undo", &|doc| {
            doc.restore_snapshot_native(before).unwrap();
        }),
    ];
    for (name, edit) in edits {
        let before = (thread_paragraphs_normalized(), thread_tables_measured());
        edit(&mut doc);
        let paragraphs = thread_paragraphs_normalized() - before.0;
        let tables = thread_tables_measured() - before.1;
        println!("{name}: {paragraphs} paragraphs, {tables} tables");
        assert!(paragraphs <= 20, "{name}: {paragraphs} of {count}");
        assert_eq!(tables, 0, "{name} measured tables that did not change");
    }
    let kept = doc.normalized_copies();
    doc.normalize_all_sections_again();
    assert_eq!(kept, doc.normalized_copies());
}
