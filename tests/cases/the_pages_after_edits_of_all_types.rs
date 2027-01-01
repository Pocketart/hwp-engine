//! After an edit, each letter that was visible is still visible, and a saved and opened file has the same pages.
//!
//! Each short sample gets edits of all types. Each longer one gets empty lines at its start, which move all its text.
//! `tests/fixtures/pages_after_edits.tsv` has the faults of today. This list can only become shorter.
#![cfg(not(target_arch = "wasm32"))]

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use lost_letters::{hidden, hidden_from, more, of_each_page, out_of_sight};
use random_edits::{Editor, ALL};
use rhwp::DocumentCore;

#[path = "../../measure/lost_letters.rs"]
#[allow(dead_code)]
mod lost_letters;
#[path = "../../measure/random_edits.rs"]
#[allow(dead_code)]
mod random_edits;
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

/// The letters that nobody can see after the edits, those that nobody can see after a save and a new opening, and the number
/// of pages with other letters after it. Of two formats, the worse one counts.
type Faults = [i64; 3];
const NO_FILE: i64 = i64::MAX;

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

fn faults(
    bytes: &[u8],
    formats: &[Format],
    what: &mut String,
    edit: impl FnOnce(&mut DocumentCore) -> String,
) -> Faults {
    let mut doc = DocumentCore::from_bytes(bytes).unwrap();
    let before = hidden(&doc, true);
    *what = edit(&mut doc);
    let pages = of_each_page(&doc, true);
    let now = hidden_from(&doc, &pages);
    let lost = more(&before, &now);
    if lost > 0 {
        *what += &format!(", nobody can see {:?}", out_of_sight(&doc));
    }
    let mut found = [lost, 0, 0];
    for format in formats {
        let file = match format {
            Format::Hwpx => doc.export_hwpx_native(),
            Format::Hwp => doc.export_hwp_with_adapter_snapshot(),
        };
        let Some(doc) = file
            .ok()
            .and_then(|file| DocumentCore::from_bytes(&file).ok())
        else {
            *what += ", no file";
            return [NO_FILE; 3];
        };
        let opened = of_each_page(&doc, true);
        let other = pages.iter().zip(&opened).filter(|(one, two)| one != two);
        let other = other.count() + pages.len().abs_diff(opened.len());
        found[1] = found[1].max(more(&now, &hidden_from(&doc, &opened)));
        found[2] = found[2].max(other as i64);
    }
    found
}

fn edits_of_all_types(name: &str, doc: &mut DocumentCore) -> String {
    // Each document has its own edits, and they are the same on each computer.
    let seed = name.bytes().fold(0xcbf2_9ce4_8422_2325, |seed: u64, byte| {
        (seed ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    });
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
        let Ok(pages) = DocumentCore::from_bytes(&bytes).map(|doc| doc.page_count()) else {
            continue;
        };
        // A long document takes too much time for both formats.
        let twin = name.ends_with('x') && path.with_extension("hwp").exists();
        let case = match pages {
            ..=SHORT => "edits",
            ..=LONGEST if !twin && !SLOW.iter().any(|slow| path.ends_with(slow)) => "lines",
            _ => continue,
        };
        let own = if name.ends_with('x') {
            Format::Hwpx
        } else {
            Format::Hwp
        };
        let mut what = String::new();
        let found = catch_unwind(AssertUnwindSafe(|| match case {
            "edits" => faults(&bytes, &[Format::Hwpx, Format::Hwp], &mut what, |doc| {
                edits_of_all_types(&name, doc)
            }),
            _ => faults(&bytes, &[own], &mut what, empty_lines_at_the_start),
        }));
        let Ok(found) = found else {
            wrong.push(format!("{name}, {case}: the engine stopped after {what}"));
            continue;
        };
        let before = known.get(&(name.clone(), case.into()));
        let row = found.map(|number| number.to_string()).join("\t");
        if found != [0; 3] {
            rows += &format!("{name}\t{case}\t{row}\n");
        }
        let limit = before.copied().unwrap_or_default();
        if (found.iter().zip(&limit)).any(|(found, limit)| found > limit) {
            wrong.push(format!(
                "{name}, {case}: {found:?}, before {limit:?}. {what}"
            ));
        } else if before.is_some() && found == [0; 3] {
            wrong.push(format!(
                "{name}, {case}: repaired, take its row out of the list"
            ));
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
