//! `문서 끼워 넣기` loses no text, no format, no number, no picture, no comment and no reference.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::model::control::Control;
use rhwp::wasm_api::HwpDocument;
use serde_json::{json, Value};

mod everything_in {
    include!("../common/everything_in.rs");
}
mod nothing_lost {
    include!("../common/nothing_lost.rs");
}
use everything_in::{difference, everything};
use nothing_lost::{numbers, open, plain, proof, references_stay, rich, Pages, OTHER, REPORT};

fn insert(doc: &mut HwpDocument, place: &Value, offset: usize, keep: &str, part: &[u8]) -> Value {
    let command = json!({"place": place, "offset": offset, "keep": keep});
    let command = serde_json::from_value(command).unwrap();
    let done = doc.insert_document_native(&command, part).unwrap();
    let done: Value = serde_json::from_str(&done).unwrap();
    assert_eq!(done["ok"], true);
    done
}

/// The place in the middle of the text.
fn middle(doc: &HwpDocument) -> Value {
    json!({"section": 0, "para": doc.document().sections[0].paragraphs.len() / 2})
}

/// Compares the lines of the two documents with those of the document after the command.
///
/// At the options below the pages, the first section of the part has no settings of its own in the document.
fn nothing_is_lost(name: &str, [before, after]: [Vec<String>; 2], part: &[String], keep: &str) {
    let looks = matches!(keep, "styles" | "pages");
    let mut part = part.to_vec();
    if keep != "pages" {
        for setting in ["section ", "columns "] {
            let found = (part.iter()).position(|line| line.trim_start().starts_with(setting));
            part.remove(found.unwrap());
        }
    }
    let without_settings = |lines: Vec<String>| -> Vec<String> {
        let start = |line: String| match line.strip_prefix("P Section \"{section}{columns}") {
            Some(text) => format!("P \"{}", text.trim_start_matches("{header}")),
            None => line.replace("P \"{header}", "P \""),
        };
        lines.into_iter().map(start).collect()
    };
    let before = without_settings(plain(before, looks));
    let part = without_settings(plain(part, looks));
    let after = without_settings(plain(after, looks));
    let both: Vec<String> = before.iter().cloned().chain(part).collect();
    let found = difference(&both, &after);
    let list = |key: &str| serde_json::from_value::<Vec<String>>(found[key].clone()).unwrap();

    // The text at the caret and a line of the part are one paragraph now.
    let text = |line: &String| {
        let start = line.strip_prefix("P \"");
        start.map(|text| text[..text.find('"').unwrap()].to_string())
    };
    let mut joined: Vec<String> = list("only before")
        .iter()
        .map(|line| text(line).unwrap_or_else(|| panic!("{name}: {found:#}")))
        .collect();
    joined.retain(|text| !text.is_empty());
    let mut new = list("only after");
    if !joined.is_empty() {
        let is_joined = |line: &String| {
            let text = text(line).unwrap_or_default();
            joined.iter().all(|part| text.contains(part)) && text.len() == joined.concat().len()
        };
        let place = new.iter().position(is_joined);
        new.remove(place.unwrap_or_else(|| panic!("{name}: {found:#}")));
    }
    // If the part has a header or pages of its own, the text after it gets those of the document again.
    for line in &new {
        assert!(before.contains(line), "{name}: {found:#}");
    }
}

#[test]
fn each_option_keeps_everything() {
    let mut part = rich();
    // The same styles have another look there.
    let bold = r##"{"bold":true,"textColor":"#0000ff"}"##;
    for style in [0, 2] {
        assert!(part.update_style_shapes(style, bold, r#"{"alignment":"center"}"#));
    }
    let data = part.export_hwpx_native().unwrap();
    let part = everything(part.document());
    for keep in ["nothing", "letters", "paragraphs", "styles", "pages"] {
        let mut doc = open(OTHER);
        let place = middle(&doc);
        let mut last = Value::Null;
        let lines = proof(keep, &mut doc, Pages::Text, |doc| {
            last = insert(doc, &place, 0, keep, &data);
        });
        nothing_is_lost(keep, lines, &part, keep);

        // A note in a caption has no place in the row of numbers, as in Hancom's program. It keeps the number 2 of its file.
        let found = numbers(&doc);
        let row = |count: usize| (1..=count).map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(found["Table"], row(22), "{keep}");
        assert_eq!(found["Picture"], row(9), "{keep}");
        assert_eq!(found["Equation"], row(7), "{keep}");
        assert_eq!(found["Endnote"], row(2), "{keep}");
        assert_eq!(
            found["Footnote"],
            ["1", "2", "3", "4", "5", "2", "6"],
            "{keep}"
        );
        let chapters = found["Heading"]
            .iter()
            .filter(|number| number.ends_with('.'));
        let last_number = if keep == "pages" { "12." } else { "20." };
        assert_eq!(chapters.last().unwrap(), last_number, "{keep}");
        let names = ["끝말 자리 (2)", "블록 자리 (2)", "끝말 자리", "블록 자리"];
        assert_eq!(found["Bookmark"], names, "{keep}");

        let (section, para) = (
            last["section"].as_u64().unwrap(),
            last["paraIdx"].as_u64().unwrap(),
        );
        let start = place["para"].as_u64().unwrap();
        references_stay(keep, &mut doc, 248, |in_section, in_para| match keep {
            "pages" => in_section as u64 == section,
            _ => (start..=para).contains(&(in_para as u64)),
        });
    }
}

/// The letter before the number of each footnote in the text.
fn letters_of_notes(doc: &mut HwpDocument, new: Option<char>) -> Vec<char> {
    let sections = doc.document_mut().sections.iter_mut();
    let paragraphs = sections.flat_map(|section| &mut section.paragraphs);
    let mut letters = Vec::new();
    for control in paragraphs.flat_map(|para| &mut para.controls) {
        if let Control::Footnote(note) = control {
            if let Some(letter) = new {
                note.before_decoration_letter = letter as u16;
            }
            letters.push(char::from_u32(note.before_decoration_letter.into()).unwrap());
        }
    }
    letters
}

/// A note can have other letters around its number than the notes of its section. A count changes only the numbers.
#[test]
fn the_notes_keep_the_letters_around_their_numbers() {
    for keep in ["nothing", "styles", "pages"] {
        let [mut doc, mut part] = [rich(), rich()];
        let old = letters_of_notes(&mut doc, Some('['));
        let new = letters_of_notes(&mut part, Some('<'));
        assert!(!old.is_empty() && old.len() == new.len());
        let data = part.export_hwpx_native().unwrap();
        let place = middle(&doc);
        insert(&mut doc, &place, 0, keep, &data);
        let mut all = letters_of_notes(&mut doc, None);
        all.sort();
        assert_eq!(
            all,
            ["<".repeat(new.len()), "[".repeat(old.len())]
                .concat()
                .chars()
                .collect::<Vec<_>>(),
            "{keep}"
        );
    }
}

#[test]
fn both_formats_keep_everything() {
    let part = rich();
    let hwp = |doc: &HwpDocument| doc.export_hwp().unwrap();
    let hwpx = |doc: &HwpDocument| doc.export_hwpx_native().unwrap();
    let target = open(OTHER);
    for (name, target, data) in [
        ("HWPX into HWP", hwp(&target), hwpx(&part)),
        ("HWP into HWPX", hwpx(&target), hwp(&part)),
        ("HWP into HWP", hwp(&target), hwp(&part)),
    ] {
        for keep in ["nothing", "pages"] {
            let name = format!("{name}, {keep}");
            let mut doc = HwpDocument::from_bytes(&target).unwrap();
            let place = middle(&doc);
            let part = everything(HwpDocument::from_bytes(&data).unwrap().document());
            let lines = proof(&name, &mut doc, Pages::Text, |doc| {
                insert(doc, &place, 0, keep, &data);
            });
            nothing_is_lost(&name, lines, &part, keep);
        }
    }
}

#[test]
fn a_cell_can_get_a_document() {
    let part = rich();
    let data = part.export_hwpx_native().unwrap();
    // A cell has no pages of its own.
    let mut part = everything(part.document());
    for line in &mut part {
        *line = line.replace("P Page ", "P ");
    }
    for keep in ["nothing", "styles"] {
        let mut doc = open("tests/fixtures/functions/insert-document-cell-into.hwpx");
        let place = json!({"section": 0, "para": 1, "cellPath": [[0, 5, 0]]});
        let end = doc.document().sections[0].paragraphs.len();
        // At the end of the text in the cell.
        let name = format!("into a cell, {keep}");
        let lines = proof(&name, &mut doc, Pages::Count, |doc| {
            insert(doc, &place, 3, keep, &data);
        });
        nothing_is_lost(keep, lines, &part, keep);
        assert_eq!(doc.document().sections[0].paragraphs.len(), end, "{keep}");
    }
}

/// A long report as the part, and as the document that gets a part.
fn long(name: &str, into: &str, part: &str, keep: &str) {
    let data = std::fs::read(part).unwrap();
    let mut doc = open(into);
    let place = middle(&doc);
    let part = everything(open(part).document());
    let lines = proof(name, &mut doc, Pages::Count, |doc| {
        insert(doc, &place, 0, keep, &data);
    });
    nothing_is_lost(name, lines, &part, keep);
}

#[test]
fn a_long_report_can_be_a_part() {
    long(
        "a report with the styles of the document",
        OTHER,
        REPORT,
        "nothing",
    );
}

#[test]
fn a_long_report_keeps_its_styles() {
    long("a report with its styles", OTHER, REPORT, "styles");
}

#[test]
fn a_long_report_can_get_a_part() {
    long("a part in a report", REPORT, OTHER, "nothing");
}
