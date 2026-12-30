//! Compares page counts with Hancom Office HWP for Mac 12.30.0. The files in `tests/fixtures/hancom_mac` come from
//! `tools/hancom_mac/export.sh`, so this test needs no Hancom program.
//!
//! For each document it compares three page counts:
//! - `open`: the document of `samples`.
//! - `letter`: the same document after one letter at the start.
//! - `saved`: the document as Hancom saved it after this letter.
//!
//! `known_faults.tsv` has each page count that is not equal to Hancom's. A new fault fails the test. A fault that is no
//! longer there fails it too, so that the list stays correct. The message has the lines to add and to remove.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::DocumentCore;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const FOLDER: &str = "tests/fixtures/hancom_mac";

fn pages(path: &Path, letter: bool) -> usize {
    let mut core = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    if letter {
        core.insert_text_native(0, 0, 0, "X").unwrap();
    }
    core.page_count() as usize
}

#[test]
fn the_page_counts_are_those_of_hancom_for_mac() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let list = std::fs::read_to_string(root.join(FOLDER).join("pages.tsv")).unwrap();
    let documents: Vec<(&str, usize, usize)> = list
        .lines()
        .skip(1)
        .map(|line| {
            let mut cells = line.split('\t');
            let mut cell = || cells.next().unwrap();
            (cell(), cell().parse().unwrap(), cell().parse().unwrap())
        })
        .collect();

    let (next, saved_files) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let found = Mutex::new(BTreeSet::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            let work = || {
                while let Some(&(name, open, letter)) =
                    documents.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let source = root.join(name);
                    let inner = name.strip_prefix("samples/").unwrap();
                    let kind = name.rsplit('.').next().unwrap();
                    let saved = root.join(FOLDER).join(format!("{inner}.typed.{kind}"));
                    let mut checks = vec![
                        ("open", open, pages(&source, false)),
                        ("letter", letter, pages(&source, true)),
                    ];
                    // A file of more than 1 MB is not in the repository.
                    if saved.exists() {
                        saved_files.fetch_add(1, Ordering::Relaxed);
                        checks.push(("saved", letter, pages(&saved, false)));
                    }
                    for (check, hancom, engine) in checks {
                        if hancom != engine {
                            let line = format!("{name}\t{check}\t{hancom}\t{engine}");
                            found.lock().unwrap().insert(line);
                        }
                    }
                }
            };
            // A deep document needs more stack than a thread has by default.
            let thread = std::thread::Builder::new().stack_size(64 << 20);
            thread.spawn_scoped(scope, work).unwrap();
        }
    });
    assert!(saved_files.into_inner() > 70, "the saved files are missing");

    let known = std::fs::read_to_string(root.join(FOLDER).join("known_faults.tsv")).unwrap();
    let known: BTreeSet<String> = known.lines().skip(1).map(str::to_owned).collect();
    let found = found.into_inner().unwrap();
    let show = |a: &BTreeSet<String>, b: &BTreeSet<String>| {
        a.difference(b).cloned().collect::<Vec<_>>().join("\n")
    };
    assert!(
        found == known,
        "new faults:\n{}\n\nno longer faults:\n{}\n",
        show(&found, &known),
        show(&known, &found),
    );
}
