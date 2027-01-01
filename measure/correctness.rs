//! Counts what an engine loses in one document: after the opening, after edits, and after a save. It uses the checks of the tests.
//!
//!   correctness types FILE     the edits of `the_pages_after_edits_of_all_types`
//!   correctness simple FILE    the edits of `text_stays_on_the_pages`
//!   correctness amounts FILE   another amount in each cell, then a save, and new and deleted rows and columns
//!   correctness undo FILE      one edit of each type, each with an undo: the pages and the content are those of before
//!   correctness hancom FILE    the page counts and the lines of each page, to compare them with the PDF of Hancom's program
//!   correctness where KIND FILE STEP FOLDER   the places of the faults, and the pages as SVG
//!
//! Each step writes one line of JSON, so the steps before a stop are not lost. `measure/correctness.mjs` runs all documents.
//! The same program measured rhwp `915ddb6e8` one time, and the values are in `measure/results/correctness-rhwp.tsv`. In a folder
//! with that version, copy `correctness.rs`, `lost_letters.rs` and `random_edits.rs` to `measure`, and `amounts.rs`, `characters.rs`
//! and `everything_in.rs` to `tests/common`. Then use `git apply measure/correctness-rhwp.patch`. Run both programs in this repository.

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use amounts::{rows_and_columns, values_of, with_amounts, BYTES};
use everything_in::{changes, everything};
use lost_letters::{
    compare_with_pdf, elsewhere, elsewhere_on, hidden_from, make, of_each_page, one_code, places,
    rest, where_hidden, Edit, Page, Thing, Things,
};
use random_edits::{is_same, page, Editor, Kind, ALL};
use rhwp::model::document::print_method_implies_nup;
use rhwp::DocumentCore;
use serde_json::{json, Value};

#[path = "../tests/common/amounts.rs"]
#[allow(dead_code)]
mod amounts;
#[path = "../tests/common/characters.rs"]
#[allow(dead_code)]
mod characters;
#[allow(dead_code)]
mod everything_in {
    include!("../tests/common/everything_in.rs");
}
#[path = "lost_letters.rs"]
#[allow(dead_code)]
mod lost_letters;
#[path = "random_edits.rs"]
#[allow(dead_code)]
mod random_edits;

/// The limits of `the_pages_after_edits_of_all_types`.
const SHORT: u32 = 12;
const EDITS: usize = 6;
const EMPTY_LINES: usize = 14;

/// The edits of `text_stays_on_the_pages`. Text to table is not one of them, because rhwp does not have it. The deleted
/// paragraph is in the middle of the document, because the first one has the settings of the section.
const SIMPLE: [(Edit, usize); 8] = [
    (Edit::Letter, 3),
    (Edit::CellLetter, 3),
    (Edit::NestedLetter, 1),
    (Edit::Words, 2),
    (Edit::CellReturn, 2),
    (Edit::Return, 2),
    (Edit::Join, 1),
    (Edit::DeleteParagraph, 2),
];

fn say(line: Value) {
    println!("{line}");
}

fn count(things: &Things) -> Value {
    let (mut letters, mut numbers, mut looks) = (0, 0, 0);
    let mut objects = serde_json::Map::new();
    for (thing, count) in things {
        match thing {
            Thing::Letter(_) => letters += count,
            Thing::Number(_) => numbers += count,
            Thing::Look(..) => looks += count,
            Thing::Object(name) => {
                objects.insert(name.to_string(), json!(count));
            }
        }
    }
    json!({"letters": letters, "numbers": numbers, "objects": objects, "formats": looks})
}

/// Each document has its own edits, and they are the same in each engine and on each computer.
fn seed(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |seed: u64, byte| {
        (seed ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    })
}

/// The same code for the signs that Hancom's fonts have at two codes. A line has such a code as `\u{f081a}`.
fn with_one_code(line: &str) -> String {
    let mut parts = line.split("\\u{f0");
    let mut all = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let code = part.get(..4).and_then(|code| code.strip_suffix('}'));
        match code.and_then(|code| u32::from_str_radix(code, 16).ok()) {
            Some(code) => {
                let sign = char::from_u32(0xf_0000 + code).map(one_code);
                all.extend(sign.into_iter().flat_map(char::escape_debug));
                all += &part[4..];
            }
            None => all = all + "\\u{f0" + part,
        }
    }
    all
}

/// All parts of the document. HWPX also writes the start of a section or of columns as a break before the same paragraph.
fn parts(doc: &DocumentCore) -> Vec<String> {
    let mut lines = everything(doc.document());
    for line in &mut lines {
        for (start, kind) in [("{section}", "Section"), ("{columns}", "MultiColumn")] {
            *line = line.replacen(&format!("P {kind} \"{start}"), &format!("P \"{start}"), 1);
        }
        *line = with_one_code(line);
    }
    lines
}

/// Gives a description of all edits. If it is the same in two engines, both made the same edits at the same places.
fn edit(kind: &str, name: &str, doc: &mut DocumentCore) -> String {
    if kind == "simple" {
        let mut made = Vec::new();
        for (edit, count) in SIMPLE {
            let first = usize::from(edit == Edit::DeleteParagraph);
            for place in places(doc.document(), edit, count).into_iter().skip(first) {
                if make(doc, edit, &place).is_some() {
                    made.push((edit, place));
                }
            }
        }
        return format!("{made:?}");
    }
    let seed = seed(name);
    let first = if doc.page_count() <= SHORT {
        let mut editor = Editor::new(seed | 1);
        let done: Vec<_> = (0..EDITS).filter_map(|_| editor.edit(doc, &ALL)).collect();
        format!("{done:?} {}", editor.random.0)
    } else {
        empty_lines_at_the_start(doc)
    };
    let written = characters::write_all(doc, (seed % 6) as usize);
    format!("{first}, {written:?}, {:?}", characters::format_all(doc))
}

fn empty_lines_at_the_start(doc: &mut DocumentCore) -> String {
    let paragraphs = &doc.document().sections[0].paragraphs;
    let Some(first) = paragraphs.iter().position(|para| para.controls.is_empty()) else {
        return "no place".into();
    };
    doc.begin_batch_native().unwrap();
    for _ in 0..EMPTY_LINES {
        doc.split_paragraph_native(0, first, 0, None).unwrap();
    }
    doc.end_batch_native().unwrap();
    format!("{EMPTY_LINES} lines before paragraph {first}")
}

fn measure(kind: &str, name: &str) {
    let bytes = std::fs::read(name).unwrap();
    let mut doc = match DocumentCore::from_bytes(&bytes) {
        Ok(doc) => doc,
        Err(error) => return say(json!({"step": "refused", "error": error.to_string()})),
    };
    let pages = of_each_page(&doc, true);
    let before = hidden_from(&doc, &pages);
    let nowhere_before = hidden_from(&doc, &of_each_page(&doc, false));
    let in_other_cell = elsewhere_on(&doc, &pages).len();
    say(json!({
        "step": "opened", "pages": doc.page_count(), "has": count(&hidden_from(&doc, &[])),
        "hidden": count(&before), "nowhere": count(&nowhere_before), "in another cell": in_other_cell,
    }));
    drop(pages);

    let what = edit(kind, name, &mut doc);
    let pages = of_each_page(&doc, true);
    let now = hidden_from(&doc, &pages);
    let nowhere = hidden_from(&doc, &of_each_page(&doc, false));
    let has = hidden_from(&doc, &[]);
    let in_other_cell_now = elsewhere_on(&doc, &pages).len();
    say(json!({
        "step": "edited", "pages": doc.page_count(), "has": count(&has),
        "hidden": count(&rest(&before, &now)), "nowhere": count(&rest(&nowhere_before, &nowhere)),
        "in another cell": in_other_cell_now.saturating_sub(in_other_cell), "what": what,
    }));

    let document = parts(&doc);
    for format in ["hwpx", "hwp"] {
        let saved = catch_unwind(AssertUnwindSafe(|| {
            let file = match format {
                "hwpx" => doc.export_hwpx_native(),
                _ => doc.export_hwp_with_adapter_snapshot(),
            };
            let opened = file.and_then(|file| DocumentCore::from_bytes(&file).map_err(Into::into));
            let opened = match opened {
                Ok(opened) => opened,
                Err(error) => return json!({"step": format, "no file": error.to_string()}),
            };
            let after = of_each_page(&opened, true);
            let same = |one: &Page, two: &Page| one.all == two.all && one.places() == two.places();
            let other = (pages.iter().zip(&after)).filter(|(one, two)| !same(one, two));
            let other = other.count() + pages.len().abs_diff(after.len());
            let changed = changes(&document, &parts(&opened));
            let count_of = |side: &str| changed[side].as_array().unwrap().len();
            json!({
                "step": format, "pages": after.len(), "hidden": count(&rest(&now, &hidden_from(&opened, &after))),
                "lost": count(&rest(&hidden_from(&opened, &[]), &has)),
                "in another cell": elsewhere_on(&opened, &after).len().saturating_sub(in_other_cell_now),
                "other pages": other, "other parts": count_of("only before").max(count_of("only after")),
                "parts at another place": count_of("at another place"), "parts": document.len(),
            })
        }));
        say(saved.unwrap_or_else(|_| json!({"step": format, "stopped": true})));
    }
}

/// Each cell of a shorter document gets another amount, as in `each_value_stays_in_its_cell`.
fn amounts_in_cells(name: &str) {
    if std::fs::metadata(name).unwrap().len() >= BYTES {
        return;
    }
    let Some(mut doc) = with_amounts(Path::new(name)) else {
        return;
    };
    let cells = |doc: &DocumentCore| {
        let values = values_of(doc).into_iter();
        let cells: BTreeMap<_, _> = values.map(|value| (value.place(), value.text)).collect();
        cells
    };
    let before = cells(&doc);
    say(json!({"step": "amounts", "cells": before.len(), "on a page": elsewhere(&doc).len()}));
    for (format, file) in [
        ("hwpx", doc.export_hwpx_native()),
        ("hwp", doc.export_hwp_with_adapter_snapshot()),
    ] {
        let opened = file.and_then(|file| DocumentCore::from_bytes(&file).map_err(Into::into));
        let Ok(opened) = opened else {
            say(json!({"step": format, "no file": true}));
            continue;
        };
        let after = cells(&opened);
        let wrong = (before.iter()).filter(|(place, text)| after.get(place) != Some(text));
        say(json!({"step": format, "cells": wrong.count(), "on a page": elsewhere(&opened).len()}));
    }
    let (made, faults) = rows_and_columns(&mut doc);
    say(json!({"step": "commands", "made": made, "wrong": faults}));
}

/// A wrong undo is one with other pages, or with another content of the document.
fn undo(name: &str) {
    let mut doc = match DocumentCore::from_bytes(&std::fs::read(name).unwrap()) {
        Ok(doc) if doc.page_count() <= SHORT => doc,
        _ => return,
    };
    let pages = |doc: &DocumentCore| -> Vec<String> {
        (0..doc.page_count())
            .map(|number| page(doc, number))
            .collect()
    };
    let mut editor = Editor::new(seed(name) | 1);
    let (mut edits, mut other_pages, mut other_parts) = (Vec::new(), Vec::new(), Vec::new());
    let (mut shown, mut content) = (pages(&doc), parts(&doc));
    for kind in ALL {
        if matches!(kind, Kind::Undo | Kind::Redo | Kind::Batch) {
            continue;
        }
        let id = doc.save_snapshot_native();
        let Some(what) = editor.edit(&mut doc, &[kind]) else {
            continue;
        };
        // The screen shows the edit before a person does the undo.
        pages(&doc);
        doc.restore_snapshot_native(id).unwrap();
        let (now, content_now) = (pages(&doc), parts(&doc));
        let same = shown.len() == now.len() && shown.iter().zip(&now).all(|(a, b)| is_same(a, b));
        edits.push(what);
        if !same {
            other_pages.push(format!("{kind:?}"));
        }
        if content != content_now {
            other_parts.push(format!("{kind:?}"));
        }
        (shown, content) = (now, content_now);
    }
    say(
        json!({"step": "undone", "what": edits, "other pages": other_pages, "other parts": other_parts}),
    );
}

/// The letters that `the_public_documents_match_hancom` compares.
fn letters(text: &str) -> Vec<char> {
    let known = |c: &char| {
        c.is_ascii_alphanumeric() || matches!(c, '\u{4E00}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7A3}')
    };
    text.chars().filter(known).collect()
}

/// The lines of the PDF that are not on the same page of the engine, as `the_public_documents_match_hancom` counts them.
fn wrong_lines(doc: &DocumentCore, lines: &str) -> (usize, usize) {
    let on_page: Vec<BTreeSet<Vec<char>>> = (0..doc.page_count())
        .map(|page| letters(&doc.extract_page_text_native(page).unwrap()))
        .map(|text| {
            (1..=4)
                .flat_map(|length| text.windows(length).map(<[char]>::to_vec))
                .collect()
        })
        .collect();
    let (mut all, mut wrong) = (0, 0);
    for line in lines.lines() {
        let (page, text) = line.split_once('\t').unwrap();
        let text = letters(text);
        if text.len() < 2 {
            continue;
        }
        let pieces: Vec<&[char]> = text.windows(text.len().min(4)).collect();
        let found = on_page
            .get(page.parse::<usize>().unwrap() - 1)
            .map_or(0, |page| {
                pieces.iter().filter(|piece| page.contains(**piece)).count()
            });
        all += 1;
        wrong += usize::from(2 * found < pieces.len());
    }
    (all, wrong)
}

fn hancom(name: &str) {
    let mut doc = match DocumentCore::from_bytes(&std::fs::read(name).unwrap()) {
        Ok(doc) => doc,
        Err(error) => return say(json!({"step": "refused", "error": error.to_string()})),
    };
    let several_on_a_sheet = print_method_implies_nup(doc.document().doc_info.print_method);
    say(
        json!({"step": "opened", "pages": doc.page_count(), "several on a sheet": several_on_a_sheet}),
    );
    // `measure/add_document.py` wrote the lines of the PDF to this file.
    let path = Path::new(name);
    let group = path
        .parent()
        .and_then(Path::file_name)
        .unwrap()
        .to_str()
        .unwrap();
    let list = format!(
        "tests/fixtures/{group}/{}.txt",
        path.file_stem().unwrap().to_str().unwrap()
    );
    if let Ok(lines) = std::fs::read_to_string(list) {
        let (all, wrong) = wrong_lines(&doc, &lines);
        say(json!({"step": "lines", "all": all, "wrong": wrong}));
        if group == "edited" {
            let pdf = compare_with_pdf(&of_each_page(&doc, true), &lines);
            let missing: i64 = pdf.missing.values().sum();
            say(json!({
                "step": "characters", "pages": pdf.pages, "all": pdf.all, "on no page": missing,
                "on another page": pdf.on_another_page,
            }));
        }
        let pages = |file: Vec<u8>| {
            DocumentCore::from_bytes(&file)
                .ok()
                .map(|doc| doc.page_count())
        };
        say(json!({
            "step": "saved", "hwp": doc.export_hwp_with_adapter().ok().and_then(pages),
            "hwpx": doc.export_hwpx_native().ok().and_then(pages),
        }));
    }
    let letter = doc
        .insert_text_native(0, 0, 0, "X")
        .ok()
        .map(|_| doc.page_count());
    say(json!({"step": "letter", "pages": letter}));
}

/// The places of the faults after a step, and the page tree as SVG, so that a person can look at them.
fn show(kind: &str, name: &str, step: &str, folder: &str) {
    let mut doc = DocumentCore::from_bytes(&std::fs::read(name).unwrap()).unwrap();
    if step != "opened" {
        edit(kind, name, &mut doc);
    }
    let saved = match step {
        "hwpx" => doc.export_hwpx_native().ok(),
        "hwp" => doc.export_hwp_with_adapter_snapshot().ok(),
        _ => None,
    };
    if let Some(file) = saved {
        doc = DocumentCore::from_bytes(&file).unwrap();
    }
    where_hidden(&doc)
        .iter()
        .for_each(|place| println!("{place}"));
    std::fs::create_dir_all(folder).unwrap();
    for page in 0..doc.page_count() {
        let svg = doc.render_page_svg_native(page).unwrap();
        std::fs::write(format!("{folder}/{:03}.svg", page + 1), svg).unwrap();
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    std::thread::scope(|scope| {
        let work = || match arguments[..] {
            ["where", kind, name, step, folder] => show(kind, name, step, folder),
            ["undo", name] => undo(name),
            ["amounts", name] => amounts_in_cells(name),
            ["hancom", name] => hancom(name),
            [kind, name] => measure(kind, name),
            _ => panic!("see the top of measure/correctness.rs"),
        };
        // A deep document needs more stack than a thread has by default.
        let thread = std::thread::Builder::new().stack_size(64 << 20);
        let done = thread.spawn_scoped(scope, work).unwrap().join();
        std::process::exit(if done.is_ok() { 0 } else { 101 });
    });
}
