//! A new, changed or deleted table, picture or table of contents gives work only for its own paragraph and for paragraphs that move.
//! The other tables of a long document keep their measurements. The oracle for the pages is a full layout.
#![cfg(not(target_arch = "wasm32"))]

use random_edits::{full, is_same, page};
use rhwp::diagnostics::perf_counters::{
    thread_body_paragraphs_composed, thread_tables_measured, WorkCounters,
};
use rhwp::document_core::ContentsOptions;
use rhwp::model::control::Control;
use rhwp::model::style::HeadType;
use rhwp::DocumentCore;

#[path = "../../measure/random_edits.rs"]
#[allow(dead_code)]
mod random_edits;

const REPORT: &str = "samples/76076_regulatory_analysis.hwp";

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// The body paragraphs that this edit composed, and the tables that it measured. A paragraph with a new number, for
/// example in the caption of a later table, needs its new composition. It does not count, and its tables do not count.
fn work(doc: &mut DocumentCore, edit: impl FnOnce(&mut DocumentCore)) -> [u64; 2] {
    let now = || [thread_body_paragraphs_composed(), thread_tables_measured()];
    let (before, old) = (now(), numbers(doc));
    edit(doc);
    let (after, new) = (now(), numbers(doc));
    assert_eq!(old.len(), new.len(), "the paragraphs with a number");
    let changed = old.iter().zip(&new).filter(|(old, new)| old.0 != new.0);
    let [paragraphs, tables] = changed.fold([0, 0], |[paragraphs, tables], (_, new)| {
        [paragraphs + 1, tables + new.1]
    });
    [
        after[0] - before[0] - paragraphs,
        // The engine can still have the measurements of a table with its old number.
        (after[1] - before[1]).saturating_sub(tables),
    ]
}

/// The numbers in each body paragraph that has one, also in its cells, text boxes and captions, and the count of its
/// tables.
fn numbers(doc: &DocumentCore) -> Vec<(Vec<String>, u64)> {
    let sections = doc.document().sections.iter();
    sections
        .flat_map(|section| &section.paragraphs)
        .map(|para| {
            let all = format!("{:?}", para.controls);
            let parts = all.split("assigned_number: ").skip(1);
            let found = parts.map(|part| part.split(',').next().unwrap().to_string());
            let tables = para.controls.iter().filter(|control| is_table(control));
            (found.collect::<Vec<_>>(), tables.count() as u64)
        })
        .filter(|(found, _)| !found.is_empty())
        .collect()
}

fn assert_full_layout(doc: &DocumentCore, what: &str) {
    let all = full(doc);
    assert_eq!(doc.page_count(), all.page_count(), "{what}");
    for number in 0..doc.page_count() {
        assert!(
            is_same(&page(doc, number), &page(&all, number)),
            "{what}: page {number}"
        );
    }
}

/// Body paragraphs with text and without objects, from the end to the start. Thus an edit does not move the next place.
fn plain(doc: &DocumentCore, count: usize) -> Vec<(usize, usize)> {
    let sections = doc.document().sections.iter().enumerate();
    let mut all: Vec<_> = sections
        .flat_map(|(s, section)| {
            let paragraphs = section.paragraphs.iter().enumerate();
            let good = paragraphs
                .filter(|(_, para)| para.controls.is_empty() && para.text.chars().count() > 4);
            good.map(move |(p, _)| (s, p))
        })
        .collect();
    if all.is_empty() {
        all.push((0, 0));
    }
    let places = (0..count).map(|n| all[(2 * n + 1) * all.len() / (2 * count)]);
    let mut places: Vec<_> = places.collect();
    places.dedup();
    places.reverse();
    places
}

fn first(doc: &DocumentCore, (s, p): (usize, usize), of: fn(&Control) -> bool) -> (usize, usize) {
    let paragraphs = &doc.document().sections[s].paragraphs;
    (p..paragraphs.len())
        .find_map(|p| Some((p, paragraphs[p].controls.iter().position(of)?)))
        .unwrap()
}

fn is_table(control: &Control) -> bool {
    matches!(control, Control::Table(_))
}

fn is_picture(control: &Control) -> bool {
    matches!(control, Control::Picture(_))
}

fn insert_picture(doc: &mut DocumentCore, (s, p): (usize, usize)) {
    let picture = std::fs::read("samples/images/san-serif.jpg").unwrap();
    doc.insert_picture_native(
        s,
        p,
        2,
        &[],
        &picture,
        14_000,
        9_000,
        700,
        450,
        "jpg",
        "",
        None,
        None,
    )
    .unwrap();
}

/// Puts a picture into the text, as one large letter.
fn insert_picture_in_text(doc: &mut DocumentCore, (s, p): (usize, usize)) {
    let picture = std::fs::read("samples/images/san-serif.jpg").unwrap();
    let size = (14_000, 9_000);
    let text = &doc.document().sections[s].paragraphs[p].text;
    let offset = text.chars().count().min(2);
    doc.insert_picture_in_text_native(s, p, &[], offset, &picture, size, (700, 450), "jpg", "")
        .unwrap();
}

#[test]
fn one_edit_in_a_long_document() {
    let mut doc = open("samples/issue10455/cheonan-waste-plan-full-252p.hwp");
    let places = plain(&doc, 3);
    // The first new object leaves the saved layout of its section. Then the engine measures all tables one time.
    doc.create_table_native(places[0].0, places[0].1, 2, 1, 1)
        .unwrap();
    let place @ (s, p) = places[1];

    let [composed, tables] = work(&mut doc, |doc| {
        doc.create_table_native(s, p, 2, 8, 4).unwrap();
    });
    assert!(composed <= 20, "a new table composes {composed} paragraphs");
    assert!(tables <= 2, "a new table measures {tables} tables");

    let (host, control) = first(&doc, place, is_table);
    let new_row = work(&mut doc, |doc| {
        doc.insert_table_row_native(s, host, control, 0, true)
            .unwrap();
    });
    assert!(new_row[0] == 1 && new_row[1] <= 3, "a new row: {new_row:?}");
    let deleted = work(&mut doc, |doc| {
        doc.delete_table_control_native(s, host, control).unwrap();
    });
    assert_eq!(deleted, [1, 0], "a deleted table");

    let added = work(&mut doc, |doc| insert_picture(doc, place));
    assert_eq!(added, [1, 0], "a new picture");
    let (host, control) = first(&doc, place, is_picture);
    let deleted = work(&mut doc, |doc| {
        doc.delete_picture_control_native(s, host, control).unwrap();
    });
    assert_eq!(deleted, [1, 0], "a deleted picture");

    let [composed, tables] = work(&mut doc, |doc| insert_picture_in_text(doc, place));
    assert!(
        composed <= 20,
        "a picture in the text composes {composed} paragraphs"
    );
    assert_eq!(tables, 0, "a picture in the text measures no table");
}

#[test]
fn a_batch_of_many_people_makes_the_pages_one_time() {
    let mut doc = open(REPORT);
    let places = plain(&doc, 20);
    let before = (WorkCounters::current(), thread_tables_measured());
    doc.begin_batch_native().unwrap();
    for (person, &place) in places.iter().enumerate() {
        let (s, p) = place;
        match person % 6 {
            0 => {
                doc.create_table_native(s, p, 2, 8, 4).unwrap();
            }
            1 => {
                let (host, control) = first(&doc, place, is_table);
                doc.insert_table_row_native(s, host, control, 0, true)
                    .unwrap();
            }
            2 => insert_picture(&mut doc, place),
            3 => {
                doc.insert_text_native(s, p, 2, "가나다").unwrap();
            }
            4 => {
                let (host, control) = first(&doc, place, is_picture);
                doc.delete_picture_control_native(s, host, control).unwrap();
            }
            _ => {
                let (host, control) = first(&doc, place, is_table);
                doc.delete_table_control_native(s, host, control).unwrap();
            }
        }
    }
    let laid_out = WorkCounters::current().since(before.0).typeset_paragraphs;
    assert_eq!(laid_out, 0, "the edits of a batch make no pages");
    // The new rows measure their own table. No other table is measured.
    let tables = thread_tables_measured() - before.1;
    assert!(tables <= 12, "the edits of a batch measure {tables} tables");
    doc.end_batch_native().unwrap();
    assert_full_layout(&doc, REPORT);
}

#[test]
fn a_new_table_in_different_documents() {
    for path in [
        REPORT,
        "samples/issue8080/overlay_table_beside_title.hwp",
        "samples/issue10142/donghae_collection_deferral_notice.hwp",
        "samples/issue8435/156618114-logo-textbox-offset.hwpx",
        "samples/cellzone-merged-end-fill.hwpx",
    ] {
        let mut doc = open(path);
        let places = plain(&doc, 3);
        for (s, p) in places {
            let length = doc.document().sections[s].paragraphs[p]
                .text
                .chars()
                .count();
            doc.create_table_native(s, p, length.min(2), 3, 2).unwrap();
            assert_full_layout(&doc, &format!("{path}: a new table near paragraph {p}"));
            let (host, control) = first(&doc, (s, p), is_table);
            doc.insert_table_row_native(s, host, control, 0, true)
                .unwrap();
            assert_full_layout(&doc, &format!("{path}: a new row near paragraph {p}"));
            doc.delete_table_control_native(s, host, control).unwrap();
            assert_full_layout(&doc, &format!("{path}: a deleted table near paragraph {p}"));
        }
    }
}

#[test]
fn a_picture_in_the_text_of_different_documents() {
    for path in [
        REPORT,
        "samples/issue8080/overlay_table_beside_title.hwp",
        "samples/issue10142/donghae_collection_deferral_notice.hwp",
        "samples/issue8435/156618114-logo-textbox-offset.hwpx",
        "samples/k-water-rfp-2024.hwp",
    ] {
        let mut doc = open(path);
        for place @ (_, p) in plain(&doc, 3) {
            insert_picture_in_text(&mut doc, place);
            assert_full_layout(&doc, &format!("{path}: a picture near paragraph {p}"));
        }
        let mut doc = open(path);
        let places = plain(&doc, 3);
        doc.begin_batch_native().unwrap();
        for place in places {
            insert_picture_in_text(&mut doc, place);
        }
        doc.end_batch_native().unwrap();
        assert_full_layout(&doc, &format!("{path}: pictures in a batch"));
    }
}

#[test]
fn a_table_of_contents_in_a_long_document() {
    let mut doc = open("samples/issue8483/report.hwp");
    let all = ContentsOptions {
        tables: true,
        pictures: true,
        equations: true,
        ..ContentsOptions::default()
    };
    // The first section has the cover, and the third one has most of the text. The first new paragraph leaves the saved
    // layout of a section. Then the engine measures all its tables one time.
    doc.split_paragraph_native(2, 0, 0, None).unwrap();
    for section in [0, 2] {
        let mut lines = 0;
        let [composed, tables] = work(&mut doc, |doc| {
            let made = doc
                .create_table_of_contents_native(section, 0, 0, &all)
                .unwrap();
            lines = (made.end_para - made.para) as u64;
        });
        assert!(
            composed <= lines + 50,
            "{lines} lines compose {composed} of 1,400 paragraphs"
        );
        assert_eq!(tables, 0, "a table of contents measures no table");
        assert_full_layout(&doc, "a new table of contents");
    }

    let shapes = &doc.document().doc_info.para_shapes;
    let headings: Vec<usize> = doc.document().sections[2]
        .paragraphs
        .iter()
        .enumerate()
        .filter(|(_, paragraph)| {
            let shape = &shapes[paragraph.para_shape_id as usize];
            let listed = shape.head_type == HeadType::Outline && shape.para_level < 3;
            listed && paragraph.text.chars().count() > 2
        })
        .map(|(index, _)| index)
        .collect();
    let heading = headings[headings.len() / 2];
    let field = doc.tables_of_contents_native()[1].field_id;
    let update = |doc: &mut DocumentCore, changed: usize, added: usize| {
        work(doc, |doc| {
            let report = doc.update_table_of_contents_native(field).unwrap();
            assert_eq!(
                (report.changed, report.added.len()),
                (changed, added),
                "{report:?}"
            );
        })
    };
    assert_eq!(update(&mut doc, 0, 0), [0, 0], "no change");
    doc.insert_text_native(2, heading, 1, "새").unwrap();
    assert_eq!(update(&mut doc, 1, 0), [1, 0], "another text");
    assert_full_layout(&doc, "another text");
    doc.split_paragraph_native(2, heading, 1, None).unwrap();
    // The next heading gets another number.
    let [composed, tables] = update(&mut doc, 2, 1);
    assert!(
        composed <= 230 && tables == 0,
        "one more line: {composed} of 1,400 paragraphs, {tables} tables"
    );
    assert_full_layout(&doc, "one more line");
}
