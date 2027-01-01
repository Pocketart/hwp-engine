//! `문자열을 표로` and `표를 문자열로` on the sample documents, with each separator: each letter, each object and each
//! setting is there after the command, after an undo, and in the saved files.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::document_core::{TableToText, TextToTable};
use rhwp::model::control::Control;
use rhwp::model::document::Document;
use rhwp::wasm_api::HwpDocument;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

#[allow(dead_code)]
mod counted {
    include!("../common/counted.rs");
}
use counted::{count, less, Count};

/// Numbers in a fixed order that looks like chance.
struct Dice(u64);
impl Dice {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % end.max(1)
    }
}

fn samples(largest: u64) -> Vec<std::path::PathBuf> {
    let (mut found, mut folders) = (Vec::new(), vec![std::path::PathBuf::from("samples")]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            let is_document = path
                .extension()
                .is_some_and(|end| end == "hwp" || end == "hwpx");
            if path.is_dir() {
                folders.push(path);
            } else if is_document && entry.metadata().unwrap().len() < largest {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// Each list of text in the body and in the cells of its tables, as the start of a place.
fn lists(document: &Document) -> Vec<(usize, usize, Option<[usize; 2]>, usize)> {
    let mut found = Vec::new();
    for (index, section) in document.sections.iter().enumerate() {
        found.push((index, 0, None, section.paragraphs.len()));
        for (para, paragraph) in section.paragraphs.iter().enumerate() {
            for (control, object) in paragraph.controls.iter().enumerate() {
                let Control::Table(table) = object else {
                    continue;
                };
                for (cell, content) in table.cells.iter().enumerate() {
                    let length = content.paragraphs.len();
                    found.push((index, para, Some([control, cell]), length));
                }
            }
        }
    }
    found
}

const SEPARATORS: [(&str, &str); 8] = [
    ("auto", "\t"),
    ("tab", "\t"),
    ("comma", ","),
    ("space", ""),
    ("spaces", ""),
    ("lines", "│┃║"),
    ("characters", ".)"),
    ("word", "의"),
];

fn separator(kind: &str, letters: &str) -> Value {
    match kind {
        "characters" | "word" => json!({"kind": kind, "text": letters}),
        _ => json!({"kind": kind}),
    }
}

/// The command is right if nothing is missing, here and in the files, and if an undo brings all back.
fn faults(
    doc: &mut HwpDocument,
    can_go: impl Fn(&str, usize) -> bool,
    act: impl FnOnce(&mut HwpDocument) -> bool,
) -> Option<Vec<String>> {
    let before = count(doc.document());
    let files = |doc: &HwpDocument| {
        [
            ("HWPX", doc.export_hwpx_native().unwrap()),
            ("HWP", doc.export_hwp().unwrap()),
        ]
    };
    let in_files = |doc: &HwpDocument| {
        files(doc).map(|(format, bytes)| {
            let opened = HwpDocument::from_bytes(&bytes).unwrap();
            (format, count(opened.document()))
        })
    };
    let undo = doc.save_snapshot_native();
    if !act(doc) {
        return None;
    }
    let after = count(doc.document());
    let mut faults = Vec::new();
    let lost = less(&before, &after);
    let lost: Count = lost
        .into_iter()
        .filter(|(name, n)| !can_go(name, *n))
        .collect();
    if !lost.is_empty() {
        faults.push(format!("lost {lost:?}"));
    }
    let saved = in_files(doc);
    doc.restore_snapshot_native(undo).unwrap();
    if count(doc.document()) != before {
        faults.push("the undo".to_string());
    }
    if saved.iter().any(|(_, count)| *count != after) {
        // Some samples have a thing that a file does not keep, also without the command.
        for ((format, saved), (_, own)) in saved.iter().zip(in_files(doc)) {
            let (lost, own) = (less(&after, saved), less(&before, &own));
            let lost = less(&lost, &own);
            if !lost.is_empty() {
                faults.push(format!("not in the {format} file {lost:?}"));
            }
        }
    }
    Some(faults)
}

fn text_to_table(doc: &mut HwpDocument, dice: &mut Dice) -> Option<String> {
    let lists = lists(doc.document());
    let (section, para, cell, length) = lists[if dice.below(3) > 0 {
        dice.below(doc.document().sections.len().min(lists.len()))
    } else {
        dice.below(lists.len())
    }];
    let first = dice.below(length);
    let last = (first + dice.below(7)).min(length - 1);
    let paragraphs = match cell {
        None => &doc.document().sections[section].paragraphs,
        Some([control, cell]) => {
            match &doc.document().sections[section].paragraphs[para].controls[control] {
                Control::Table(table) => &table.cells[cell].paragraphs,
                _ => unreachable!(),
            }
        }
    };
    let mut edge = |at: usize, all: usize| {
        let length = paragraphs[at].text.chars().count();
        [all, all, 0, dice.below(length + 1)][dice.below(4)].min(length)
    };
    let start = edge(first, 0);
    let end = edge(last, usize::MAX);
    let place = match cell {
        None => json!({"section": section, "para": first}),
        Some([control, cell]) => {
            json!({"section": section, "para": para, "cellPath": [[control, cell, first]]})
        }
    };
    let (kind, letters) = SEPARATORS[dice.below(SEPARATORS.len())];
    let command = json!({
        "range": {"place": place, "start": start, "endPara": last, "end": end},
        "separator": separator(kind, letters), "keepSeparator": dice.below(4) == 0,
    });
    let name = command.to_string();
    let command: TextToTable = serde_json::from_value(command).unwrap();
    let line = |name: &str| {
        name.chars()
            .all(|letter| ('\u{2500}'..='\u{257f}').contains(&letter))
    };
    let faults = faults(
        doc,
        |name, _| letters.contains(name) || (kind == "lines" && line(name)),
        |doc| doc.text_to_table_native(&command).is_ok(),
    )?;
    Some(if faults.is_empty() {
        String::new()
    } else {
        format!("{name}: {faults:?}")
    })
}

fn table_to_text(doc: &mut HwpDocument, dice: &mut Dice) -> Option<String> {
    let mut tables = Vec::new();
    for (section, content) in doc.document().sections.iter().enumerate() {
        for (para, paragraph) in content.paragraphs.iter().enumerate() {
            for (control, object) in paragraph.controls.iter().enumerate() {
                let Control::Table(table) = object else {
                    continue;
                };
                tables.push((
                    json!({"section": section, "para": para}),
                    control,
                    table.caption.is_some(),
                ));
                for (cell, content) in table.cells.iter().enumerate() {
                    for (inner_para, paragraph) in content.paragraphs.iter().enumerate() {
                        for (inner, object) in paragraph.controls.iter().enumerate() {
                            if let Control::Table(table) = object {
                                let path = json!({"section": section, "para": para, "cellPath": [[control, cell, inner_para]]});
                                tables.push((path, inner, table.caption.is_some()));
                            }
                        }
                    }
                }
            }
        }
    }
    if tables.is_empty() {
        return None;
    }
    let (place, control, has_caption) = tables.swap_remove(dice.below(tables.len()));
    let (kind, letters) = SEPARATORS[dice.below(SEPARATORS.len())];
    let command =
        json!({"place": place, "control": control, "separator": separator(kind, letters)});
    let name = command.to_string();
    let command: TableToText = serde_json::from_value(command).unwrap();
    // The number in a caption becomes letters.
    let can_go = |name: &str, count: usize| {
        (name == "{Table}" && count == 1) || (name == "{AutoNumber}" && has_caption)
    };
    let faults = faults(doc, can_go, |doc| {
        doc.table_to_text_native(&command).is_ok()
    })?;
    Some(if faults.is_empty() {
        String::new()
    } else {
        format!("{name}: {faults:?}")
    })
}

/// Some commands on each of these documents, in all threads of the computer.
fn on_samples(
    largest: u64,
    step: usize,
    times: usize,
    command: impl Fn(&mut HwpDocument, &mut Dice) -> Option<String> + Sync,
) {
    let samples = samples(largest);
    let (next, good, found) = (AtomicUsize::new(0), AtomicUsize::new(0), Mutex::new(vec![]));
    let threads = std::thread::available_parallelism().map_or(2, |count| count.get());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed) * step;
                let Some(path) = samples.get(index) else {
                    return;
                };
                let Ok(mut doc) = HwpDocument::from_bytes(&std::fs::read(path).unwrap()) else {
                    continue;
                };
                let mut dice = Dice(0x9E37_79B9_7F4A_7C15 ^ ((index as u64 + 1) << 20));
                for _ in 0..times {
                    match command(&mut doc, &mut dice) {
                        Some(fault) if fault.is_empty() => {
                            good.fetch_add(1, Ordering::Relaxed);
                        }
                        Some(fault) => {
                            let fault = format!("{}: {fault}", path.display());
                            found.lock().unwrap().push(fault);
                        }
                        None => {}
                    }
                }
            });
        }
    });
    let mut found = found.into_inner().unwrap();
    found.sort();
    let good = good.into_inner();
    eprintln!("{good} commands are right");
    assert!(
        found.is_empty(),
        "{} faults, {good} right:\n{}",
        found.len(),
        found.join("\n")
    );
    assert!(good > 100, "only {good} commands");
}

/// Paragraphs without a letter that have a picture, tables, notes, or the place of the page number.
#[test]
fn paragraphs_without_text_keep_their_objects() {
    let cases = [
        ("issue7500/tac_table_host_spaces.hwp", 0, 4..5, "lines"),
        ("hcar-001.hwp", 2, 5..8, "lines"),
        (
            "semanticist21-20261123/table-cell-notes.hwpx",
            0,
            1..3,
            "lines",
        ),
        (
            "basic/issue2007_nested_cell_pagination_42065.hwp",
            0,
            3..7,
            "tab",
        ),
        (
            "issue8773/field_led_wide_table_nofield.hwpx",
            0,
            12..14,
            "space",
        ),
    ];
    for (name, section, lines, kind) in cases {
        let data = std::fs::read(format!("samples/{name}")).unwrap();
        for end_of_last in [true, false] {
            let mut doc = HwpDocument::from_bytes(&data).unwrap();
            let last = &doc.document().sections[section].paragraphs[lines.end];
            let end = if end_of_last {
                last.text.chars().count()
            } else {
                0
            };
            let command = json!({
                "range": {"place": {"section": section, "para": lines.start}, "start": 0, "endPara": lines.end, "end": end},
                "separator": {"kind": kind},
            });
            let command: TextToTable = serde_json::from_value(command).unwrap();
            let is_line = |name: &str| ["\t", "│", "─"].contains(&name);
            let found = faults(
                &mut doc,
                |name, _| is_line(name),
                |doc| doc.text_to_table_native(&command).is_ok(),
            );
            assert_eq!(found, Some(Vec::new()), "{name}, to offset {end}");
        }
    }
}

#[test]
fn a_table_from_text_keeps_everything() {
    on_samples(120_000, 6, 4, text_to_table);
}

#[test]
fn the_text_of_a_table_keeps_everything() {
    on_samples(120_000, 6, 3, table_to_text);
}

/// All samples, for a change of these commands. It takes some minutes.
#[test]
#[ignore]
fn all_samples_keep_everything() {
    on_samples(400_000, 1, 12, text_to_table);
    on_samples(400_000, 1, 8, table_to_text);
}
