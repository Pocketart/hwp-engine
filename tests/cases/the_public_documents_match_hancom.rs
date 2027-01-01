//! Compares the documents of `samples/public`, `samples/stress` and `samples/functions` with the PDFs that HWP for Mac made from them.
//!
//! `measure/add_document.py` adds a document. It writes the lines of the PDF to `tests/fixtures/public/NAME.txt`, so this
//! test reads no PDF. `NAME.hwp` and `NAME.hwpx` are the same document and have one PDF. A line is on the correct page if
//! the same page of the engine has at least half of its pieces of four letters. `measure/layout.py --public` also measures
//! the distance of each line.
//!
//! `results.tsv` has one row for each document. If a number changes, the test fails and writes the new rows to
//! `output/public-results.tsv`. If a row is worse, find out why before you replace the old one. For the documents of
//! `samples/stress`, the folder and the file have `stress` in place of `public`. The same is true for `functions`: each of
//! these small documents shows one function of Hancom's program, such as columns of different widths. The documents of `work` are those
//! that `measure/work/references.mjs` keeps after the work of a person in the editor.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::DocumentCore;
use std::collections::BTreeSet;
use std::path::Path;

const HEADER: &str = "document\tpages in the PDF\tpages\tpages after a save as HWP\tpages after a save as HWPX\tlines\tlines not on their page";

fn letters(text: &str) -> Vec<char> {
    let known = |c: &char| {
        c.is_ascii_alphanumeric() || matches!(c, '\u{4E00}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7A3}')
    };
    text.chars().filter(known).collect()
}

fn pieces(text: &[char]) -> Vec<&[char]> {
    if text.len() < 4 {
        vec![text]
    } else {
        text.windows(4).collect()
    }
}

fn row(name: &str, group: &str, root: &Path) -> String {
    let file = std::fs::read(root.join("samples").join(group).join(name)).unwrap();
    let core = DocumentCore::from_bytes(&file).unwrap();
    let (stem, _) = name.rsplit_once('.').unwrap();
    let lines =
        std::fs::read_to_string(root.join(format!("tests/fixtures/{group}/{stem}.txt"))).unwrap();
    let lines: Vec<(usize, Vec<char>)> = lines
        .lines()
        .map(|line| line.split_once('\t').unwrap())
        .map(|(page, text)| (page.parse().unwrap(), letters(text)))
        .filter(|(_, text)| text.len() > 1)
        .collect();
    let in_pdf = lines.last().unwrap().0;

    let pages: Vec<Vec<char>> = (0..core.page_count())
        .map(|page| letters(&core.extract_page_text_native(page).unwrap()))
        .collect();
    let on_page: Vec<BTreeSet<&[char]>> = pages
        .iter()
        .map(|text| (1..=4).flat_map(|length| text.windows(length)).collect())
        .collect();
    let wrong = lines.iter().filter(|(page, text)| {
        let pieces = pieces(text);
        let found = on_page.get(page - 1).map_or(0, |all| {
            pieces.iter().filter(|piece| all.contains(*piece)).count()
        });
        2 * found < pieces.len()
    });

    let reopened = |bytes: Vec<u8>| DocumentCore::from_bytes(&bytes).unwrap().page_count();
    format!(
        "{name}\t{in_pdf}\t{}\t{}\t{}\t{}\t{}",
        pages.len(),
        reopened(core.export_hwp_with_adapter().unwrap()),
        reopened(core.export_hwpx_native().unwrap()),
        lines.len(),
        wrong.count(),
    )
}

#[test]
fn the_pages_and_lines_are_those_of_hancom() {
    compare("public");
}

#[test]
fn the_pages_and_lines_of_large_documents_are_those_of_hancom() {
    compare("stress");
}

#[test]
fn the_pages_and_lines_of_each_function_are_those_of_hancom() {
    compare("functions");
}

#[test]
fn the_pages_and_lines_after_the_work_of_a_person_are_those_of_hancom() {
    compare("work");
}

fn compare(group: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut names: Vec<String> = std::fs::read_dir(root.join("samples").join(group))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| !name.ends_with(".md"))
        .collect();
    names.sort();
    let found: Vec<String> = std::thread::scope(|scope| {
        // A deep document needs more stack than a thread has by default.
        let threads: Vec<_> = names
            .iter()
            .map(|name| {
                std::thread::Builder::new()
                    .stack_size(64 << 20)
                    .spawn_scoped(scope, || row(name, group, root))
                    .unwrap()
            })
            .collect();
        threads
            .into_iter()
            .map(|thread| thread.join().unwrap())
            .collect()
    });
    let found = format!("{HEADER}\n{}\n", found.join("\n"));
    let kept = format!("tests/fixtures/{group}/results.tsv");
    let known = std::fs::read_to_string(root.join(&kept)).unwrap_or_default();
    if found != known {
        // The output of a test loses the tabs, so the new rows go into a file.
        std::fs::create_dir_all(root.join("output")).unwrap();
        let new = format!("output/{group}-results.tsv");
        std::fs::write(root.join(&new), &found).unwrap();
        panic!("compare {new} with {kept}:\n{found}");
    }
}

/// A Mac can write a Korean name with separate letters. Then a program on another computer does not find the file.
#[test]
fn the_korean_names_have_no_separate_letters() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut folders: Vec<_> = ["samples", "pdf", "tests/fixtures", "saved", "template"]
        .map(|name| root.join(name))
        .into();
    let mut wrong = Vec::new();
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for path in entries.map(|entry| entry.unwrap().path()) {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if name.chars().any(|c| matches!(c, '\u{1100}'..='\u{11FF}')) {
                wrong.push(path.display().to_string());
            }
            if path.is_dir() {
                folders.push(path);
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "write these names in the form NFC:\n{}",
        wrong.join("\n")
    );
}
