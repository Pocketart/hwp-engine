//! After an edit, each letter, number, picture and table that was visible is still visible with its look, and a saved and
//! opened file has the same pages.
//!
//! Each short sample gets edits of all types. Each longer one gets empty lines at its start, which move all its text. All of
//! them get numbers, signs, emojis and the letters of many languages in their real paragraphs, cells, captions and notes, and
//! formats of selections.
//! `tests/fixtures/pages_after_edits.tsv` has the faults of today. This list can only become shorter.
#![cfg(not(target_arch = "wasm32"))]

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use everything_in::{changes, everything};
use lost_letters::{
    hidden, hidden_from, more, numbers, of_each_page, rest, where_hidden, Page, Things,
};
use random_edits::{Editor, ALL};
use rhwp::DocumentCore;

#[path = "../../measure/lost_letters.rs"]
#[allow(dead_code)]
mod lost_letters;
#[path = "../../measure/random_edits.rs"]
#[allow(dead_code)]
mod random_edits;
mod everything_in {
    include!("../common/everything_in.rs");
}
mod characters {
    include!("../common/characters.rs");
}
#[macro_use]
mod parts {
    include!("../common/parts.rs");
}

const KNOWN: &str = "tests/fixtures/pages_after_edits.tsv";
/// A longer document needs too much time for edits of all types.
const SHORT: u32 = 12;
const EDITS: usize = 6;
/// The first page of most documents has less room than this.
const EMPTY_LINES: usize = 14;
const LONGEST: u32 = 400;
/// The layout of these two takes 49 and 21 seconds here.
const SLOW: [&str; 2] = [
    "issue2063_huge_cellbreak_table.hwp",
    "1130000-201900011_D0150004-1-002_2017년기준 시장구조조사.hwp",
];

/// 1. The things that nobody can see after the opening or after the edits: letters, numbers, objects, and letters with
///    another look.
/// 2. Those of them that are whole numbers.
/// 3. The things that nobody can see after a save and a new opening.
/// 4. Those of them that are whole numbers.
/// 5. The pages that show something else after it, or a text of another place of the document.
/// 6. The parts of the document that are different after it or at another place, for example an amount in another cell:
///    paragraphs with their formats, tables, pictures, notes.
///
/// Of two formats, the worse one counts.
type Faults = [i64; 6];
const NO_FILE: i64 = i64::MAX;

#[derive(Clone, Copy)]
enum Format {
    Hwpx,
    Hwp,
}

fn documents(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            documents(&path, found);
        } else if matches!(path.extension(), Some(kind) if kind == "hwp" || kind == "hwpx") {
            found.push(path);
        }
    }
}

fn is_worse(found: &Faults, limit: &Faults) -> bool {
    found.iter().zip(limit).any(|(found, limit)| found > limit)
}

/// What a document loses after an edit, and then after a save in each of the formats.
fn faults(
    mut doc: DocumentCore,
    before: &Things,
    formats: &[Format],
    limit: &Faults,
    what: &mut String,
    edit: impl FnOnce(&mut DocumentCore) -> String,
) -> Faults {
    *what = edit(&mut doc);
    let pages = of_each_page(&doc, true);
    let now = hidden_from(&doc, &pages);
    let lost = rest(before, &now);
    let mut found = [more(before, &now), numbers(&lost), 0, 0, 0, 0];
    if is_worse(&found, limit) {
        let mut places = where_hidden(&doc);
        places.truncate(5);
        *what += &format!(", nobody can see {lost:?}, in {places:#?}");
    }
    let document = everything(doc.document());
    for format in formats {
        let file = match format {
            Format::Hwpx => doc.export_hwpx_native(),
            Format::Hwp => doc.export_hwp_with_adapter_snapshot(),
        };
        let opened = file
            .ok()
            .and_then(|file| DocumentCore::from_bytes(&file).ok());
        let Some(opened) = opened else {
            *what += ", no file";
            return [NO_FILE; 6];
        };
        let pages_after = of_each_page(&opened, true);
        let lost = rest(&now, &hidden_from(&opened, &pages_after));
        let same = |one: &Page, two: &Page| one.all == two.all && one.places() == two.places();
        let other = (pages.iter().zip(&pages_after)).filter(|(one, two)| !same(one, two));
        let other = other.count() + pages.len().abs_diff(pages_after.len());
        let parts = changes(&document, &everything(opened.document()));
        let count = |side: &str| parts[side].as_array().unwrap().len();
        let worst = count("only before").max(count("only after")) + count("at another place");
        if worst as i64 > limit[5] {
            let parts: String = parts.to_string().chars().take(900).collect();
            *what += &format!(", a saved file has other parts: {parts}");
        }
        let numbers = [
            lost.values().sum(),
            numbers(&lost),
            other as i64,
            worst as i64,
        ];
        for (found, number) in found[2..].iter_mut().zip(numbers) {
            *found = number.max(*found);
        }
    }
    found
}

fn edits_of_all_types(seed: u64, doc: &mut DocumentCore) -> String {
    let mut editor = Editor::new(seed | 1);
    let done: Vec<_> = (0..EDITS).filter_map(|_| editor.edit(doc, &ALL)).collect();
    format!("{done:?}")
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

fn part(number: usize) {
    let mut found = Vec::new();
    documents(Path::new("samples"), &mut found);
    let known: BTreeMap<(String, String), Faults> = std::fs::read_to_string(KNOWN)
        .unwrap_or_default()
        .lines()
        .map(|line| {
            let mut parts = line.split('\t');
            let key = (parts.next().unwrap().into(), parts.next().unwrap().into());
            let numbers: Vec<i64> = parts.map(|number| number.parse().unwrap()).collect();
            (key, numbers.try_into().unwrap())
        })
        .collect();
    let (mut rows, mut wrong) = (String::new(), Vec::new());
    for path in parts::files_of_part(number, found, |path| path) {
        let name = path.to_str().unwrap().to_string();
        let bytes = std::fs::read(&path).unwrap();
        let Ok(doc) = DocumentCore::from_bytes(&bytes) else {
            continue;
        };
        // A long document takes too much time for both formats.
        let twin = name.ends_with('x') && path.with_extension("hwp").exists();
        let slow = twin || SLOW.iter().any(|slow| path.ends_with(slow));
        let case = match doc.page_count() {
            ..=SHORT => "edits",
            ..=LONGEST if !slow => "lines",
            _ => continue,
        };
        let limit = |case: &str| known.get(&(name.clone(), case.into())).copied();
        let mut compare = |case: &str, found: Faults, what: &str| {
            if found != [0; 6] {
                let row = found.map(|number| number.to_string()).join("\t");
                rows += &format!("{name}\t{case}\t{row}\n");
            }
            let before = limit(case).unwrap_or_default();
            if is_worse(&found, &before) {
                wrong.push(format!(
                    "{name}, {case}: {found:?}, before {before:?}. {what}"
                ));
            } else if before != [0; 6] && found == [0; 6] {
                wrong.push(format!(
                    "{name}, {case}: repaired, take its row out of the list"
                ));
            }
        };
        let before = hidden(&doc, true);
        let opened = [before.values().sum(), numbers(&before), 0, 0, 0, 0];
        let worse = is_worse(&opened, &limit("opened").unwrap_or_default());
        let places = if worse {
            where_hidden(&doc)
        } else {
            Vec::new()
        };
        compare("opened", opened, &format!("{places:#?}"));

        let own = if name.ends_with('x') {
            Format::Hwpx
        } else {
            Format::Hwp
        };
        let formats = if case == "edits" {
            vec![Format::Hwpx, Format::Hwp]
        } else {
            vec![own]
        };
        // Each document has its own edits, and they are the same on each computer.
        let seed = name.bytes().fold(0xcbf2_9ce4_8422_2325, |seed: u64, byte| {
            (seed ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
        });
        let mut what = String::new();
        let found = catch_unwind(AssertUnwindSafe(|| {
            let limit = limit(case).unwrap_or_default();
            faults(doc, &before, &formats, &limit, &mut what, |doc| {
                let first = match case {
                    "edits" => edits_of_all_types(seed, doc),
                    _ => empty_lines_at_the_start(doc),
                };
                let written = characters::write_all(doc, (seed % 6) as usize);
                format!("{first}, {written:?}, {:?}", characters::format_all(doc))
            })
        }));
        match found {
            Ok(found) => compare(case, found, &what),
            Err(_) => wrong.push(format!("{name}, {case}: the engine stopped after {what}")),
        }
    }
    let output = Path::new("output/pages-after-edits");
    std::fs::create_dir_all(output).unwrap();
    std::fs::write(output.join(format!("{number:02}.tsv")), rows).unwrap();
    assert!(
        wrong.is_empty(),
        "{}\nIf this is correct: cat output/pages-after-edits/*.tsv | LC_ALL=C sort > {KNOWN}",
        wrong.join("\n")
    );
}

tests_of_parts!(part);
