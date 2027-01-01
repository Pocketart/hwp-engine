//! Compares edited documents with what Hancom's program makes from them.
//!
//! Each document of `tests/fixtures/edited` is a real one. Our engine wrote numbers, signs, emojis and the letters of 16
//! languages in its text, cells, captions, text boxes and notes, and gave formats to parts of it. Then HWP for Mac 12.30.0
//! opened the file, made a PDF, wrote one letter `X` at the start and saved it. `NAME.txt` has the text of the PDF and
//! `NAME.hancom.hwpx` is the saved file, so this test needs no Hancom program. `measure/add_document.py` adds a document.
//!
//! `results.tsv` has one row for each document. If a number changes, the test fails and writes the new rows to
//! `output/edited-results.tsv`. If a row is worse, find out why before you replace the old one.
#![cfg(not(target_arch = "wasm32"))]

use lost_letters::{of_document, of_each_page, rest, Thing, Things};
use rhwp::DocumentCore;
use std::path::Path;

#[allow(dead_code)]
mod lost_letters {
    include!("../../measure/lost_letters.rs");
}

const FOLDER: &str = "tests/fixtures/edited";
const HEADER: &str = "document\tpages in the PDF\tpages\tpages of Hancom's file\tcharacters in the PDF\tof them on no page\ton another page\tnumbers that Hancom's file does not have\tother things that it does not have\tthings that only it has";

/// The new letter `X` has these looks: bold, italic, underline, strikethrough, color and size.
const LOOKS_OF_A_LETTER: i64 = 6;

/// The characters that have ink, and how many times each one occurs.
fn characters(text: &str) -> Things {
    let mut found = Things::new();
    for letter in text.chars() {
        // Hancom writes some signs with a private code of its fonts, and the dots of a tab as letters.
        let other = matches!(letter as u32, 0xad | 0xb7 | 0xe000..=0xf8ff | 0xfffe | 0xf_0000..);
        if !(letter.is_whitespace() || letter.is_control() || other) {
            *found.entry(Thing::Letter(letter)).or_default() += 1;
        }
    }
    found
}

fn count(things: &Things, what: impl Fn(&Thing) -> bool) -> i64 {
    let counted = things.iter().filter(|(thing, _)| what(thing));
    counted.map(|(_, count)| count).sum()
}

fn row(name: &str, folder: &Path) -> String {
    let open = |name: &str| DocumentCore::from_bytes(&std::fs::read(folder.join(name)).unwrap());
    let (stem, kind) = name.rsplit_once('.').unwrap();
    let doc = open(name).unwrap();
    let hancom = open(&format!("{stem}.hancom.{kind}")).unwrap();

    let text = std::fs::read_to_string(folder.join(format!("{stem}.txt"))).unwrap();
    let mut pdf: Vec<Things> = Vec::new();
    for line in text.lines() {
        let (page, line) = line.split_once('\t').unwrap();
        pdf.resize(page.parse().unwrap(), Things::new());
        for (letter, count) in characters(line) {
            *pdf.last_mut().unwrap().entry(letter).or_default() += count;
        }
    }
    let pages: Vec<Things> = of_each_page(&doc, true)
        .into_iter()
        .map(|page| page.all)
        .collect();
    let sum = |pages: &[Things]| {
        let mut all = Things::new();
        for (thing, count) in pages.iter().flatten() {
            *all.entry(thing.clone()).or_default() += count;
        }
        all
    };
    let missing = count(&rest(&sum(&pages), &sum(&pdf)), |_| true);
    let none = Things::new();
    let on_their_page = pdf.iter().enumerate();
    let not_there: i64 = on_their_page
        .map(|(page, things)| count(&rest(pages.get(page).unwrap_or(&none), things), |_| true))
        .sum();

    let (ours, mut theirs) = (of_document(&doc), of_document(&hancom));
    *theirs.entry(Thing::Letter('X')).or_default() -= 1;
    let lost = rest(&theirs, &ours);
    let number = |thing: &Thing| matches!(thing, Thing::Number(_));
    if std::env::var("SHOW").is_ok() {
        println!(
            "{name}\n  lost {lost:?}\n  only there {:?}",
            rest(&ours, &theirs)
        );
        println!("  on no page {:?}", rest(&sum(&pages), &sum(&pdf)));
    }
    format!(
        "{name}\t{}\t{}\t{}\t{}\t{missing}\t{}\t{}\t{}\t{}",
        pdf.len(),
        pages.len(),
        hancom.page_count(),
        count(&sum(&pdf), |_| true),
        not_there - missing,
        count(&lost, number),
        count(&lost, |thing| !number(thing)),
        count(&rest(&ours, &theirs), |_| true) - LOOKS_OF_A_LETTER,
    )
}

#[test]
fn the_pages_and_the_saved_file_of_hancom_have_all_that_the_edits_wrote() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folder = root.join(FOLDER);
    let mut names: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.contains(".hwp") && !name.contains(".hancom."))
        .collect();
    names.sort();
    assert!(names.len() >= 14, "the documents are missing");
    let found: Vec<String> = std::thread::scope(|scope| {
        // A deep document needs more stack than a thread has by default.
        let threads: Vec<_> = (names.iter())
            .map(|name| {
                std::thread::Builder::new()
                    .stack_size(64 << 20)
                    .spawn_scoped(scope, || row(name, &folder))
                    .unwrap()
            })
            .collect();
        let rows = threads.into_iter().map(|thread| thread.join().unwrap());
        rows.collect()
    });
    let found = format!("{HEADER}\n{}\n", found.join("\n"));
    let known = std::fs::read_to_string(folder.join("results.tsv")).unwrap_or_default();
    if found != known {
        // The output of a test loses the tabs, so the new rows go into a file.
        std::fs::create_dir_all(root.join("output")).unwrap();
        std::fs::write(root.join("output/edited-results.tsv"), &found).unwrap();
        panic!("compare output/edited-results.tsv with {FOLDER}/results.tsv:\n{found}");
    }
}
