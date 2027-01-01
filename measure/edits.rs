//! Edits documents, to compare two builds of the engine.
//!
//!   edits check SEEDS STEPS PLACE...   random edits: one line for each edit, with a hash of the document and its pages
//!   edits undo SEEDS STEPS PLACE...    random edits, each with an undo and a redo: one line for each one with other pages
//!   edits saved LETTERS PLACE...       a letter in some paragraphs: the lines that a save moves, or that undo leaves moved
//!   edits lost COUNT PLACE...          simple edits at COUNT places of each type: the letters that leave all pages
//!   edits show SEED STEP FILE          the paragraphs and the boxes of all pages after this edit of `check`
//!   edits time ROUNDS FILE...          the median time and the work of common edits
//!
//! The lines of `check` are equal in two builds if both make the same documents and the same pages. The end of a line
//! says which pages a full layout of the same document changes. A PLACE is a file or a folder. `--pages N` leaves out
//! documents with more pages, `--kinds Letter,Return` makes only these edits, and `--every N` compares the pages only
//! after each Nth edit. `--part 0/4` takes one of four parts of the documents. `check` compares pages as SVG, from the
//! trees that the engine keeps for the screen. `time --small` leaves out the batches with 10,000 edits.

use std::collections::BTreeMap;
use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use hash::Hash;
use random_edits::{Editor, Kind, ALL, FORMATS};
use rhwp::diagnostics::perf_counters as counters;
use rhwp::model::control::Control;
use rhwp::DocumentCore;

#[path = "hash.rs"]
mod hash;
#[path = "lost_letters.rs"]
#[allow(dead_code)]
mod lost_letters;
#[path = "random_edits.rs"]
#[allow(dead_code)]
mod random_edits;
#[path = "saved_letters.rs"]
mod saved_letters;

struct Check {
    visible: bool,
    twice: bool,
    edits: Vec<lost_letters::Edit>,
    seeds: usize,
    steps: usize,
    every: usize,
    pages: u32,
    kinds: Vec<Kind>,
}

fn pages(doc: &DocumentCore) -> Vec<String> {
    (0..doc.page_count())
        .map(|page| doc.render_page_svg_native(page).unwrap_or_default())
        .collect()
}

fn all(pages: &[String]) -> u64 {
    let mut out = Hash::new();
    for page in pages {
        out.add(&Hash::of(page.as_bytes()).to_le_bytes());
    }
    out.0
}

fn panic_text(error: Box<dyn std::any::Any + Send>) -> String {
    let text = error
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| error.downcast_ref::<&str>().map(|text| text.to_string()))
        .unwrap_or_default();
    text.replace('\n', " ")
}

fn first_number(seed: usize) -> u64 {
    0x5eed_2026 + 7919 * seed as u64
}

fn check(path: &Path, seed: usize, options: &Check, out: &mut Vec<String>) {
    let bytes = std::fs::read(path).unwrap();
    let Ok(mut doc) = DocumentCore::from_bytes(&bytes) else {
        return;
    };
    if doc.page_count() > options.pages {
        return;
    }
    let name = format!("{}\t{seed}", path.display());
    let mut editor = Editor::new(first_number(seed));
    pages(&doc);
    for step in 1..=options.steps {
        let edited = catch_unwind(AssertUnwindSafe(|| editor.edit(&mut doc, &options.kinds)));
        let what = match edited {
            Ok(Some(what)) => what,
            Ok(None) => return,
            Err(error) => {
                out.push(format!("{name}\t{step}\tpanic: {}", panic_text(error)));
                return;
            }
        };
        let content = hash::paragraphs(&doc);
        if step % options.every != 0 && step != options.steps {
            out.push(format!("{name}\t{step}\t{what}\t{content}"));
            continue;
        }
        let compared = catch_unwind(AssertUnwindSafe(|| {
            let now = pages(&doc);
            let full = pages(&random_edits::full(&doc));
            let other: Vec<String> = (0..now.len().max(full.len()))
                .filter(|&page| match (now.get(page), full.get(page)) {
                    (Some(now), Some(full)) => !random_edits::is_same(now, full),
                    _ => true,
                })
                .map(|page| page.to_string())
                .collect();
            format!(
                "{} pages {:016x}\tother in a full layout of {}: {}",
                now.len(),
                all(&now),
                full.len(),
                if other.is_empty() {
                    "none".into()
                } else {
                    other.join(",")
                }
            )
        }));
        let compared = compared.unwrap_or_else(|error| format!("panic: {}", panic_text(error)));
        out.push(format!("{name}\t{step}\t{what}\t{content}\t{compared}"));
    }
}

/// The pages after each undo are those before the edit, and the pages after its redo are those after the edit.
fn undo(path: &Path, seed: usize, options: &Check, out: &mut Vec<String>) {
    let bytes = std::fs::read(path).unwrap();
    let Ok(mut doc) = DocumentCore::from_bytes(&bytes) else {
        return;
    };
    if doc.page_count() > options.pages {
        return;
    }
    let name = format!("{}\t{seed}", path.display());
    let kinds: Vec<Kind> = (options.kinds.iter().copied())
        .filter(|kind| !matches!(kind, Kind::Undo | Kind::Redo))
        .collect();
    let mut editor = Editor::new(first_number(seed));
    let mut before = (hash::paragraphs(&doc), pages(&doc));
    for step in 1..=options.steps {
        let states = [doc.save_snapshot_native(), {
            let Some(what) = editor.edit(&mut doc, &kinds) else {
                return;
            };
            out.push(format!("{name}\t{step}\t{what}"));
            doc.save_snapshot_native()
        }];
        let after = (hash::paragraphs(&doc), pages(&doc));
        for (act, id, wanted) in [("undo", states[0], &before), ("redo", states[1], &after)] {
            doc.restore_snapshot_native(id).unwrap();
            let (content, now) = (hash::paragraphs(&doc), pages(&doc));
            let other: Vec<String> = (0..now.len().max(wanted.1.len()))
                .filter(|&page| match (now.get(page), wanted.1.get(page)) {
                    (Some(now), Some(wanted)) => !random_edits::is_same(now, wanted),
                    _ => true,
                })
                .map(|page| page.to_string())
                .collect();
            if content != wanted.0 {
                out.push(format!("{name}\t{step}\t{act}: other text"));
            }
            if !other.is_empty() {
                out.push(format!(
                    "{name}\t{step}\t{act}: other pages {}",
                    other.join(",")
                ));
            }
        }
        for id in states {
            doc.discard_snapshot_native(id);
        }
        before = after;
    }
}

fn show(path: &Path, seed: usize, steps: usize, kinds: &[Kind]) {
    let mut doc = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    let mut editor = Editor::new(first_number(seed));
    for step in 1..=steps {
        println!("{step} {:?}", editor.edit(&mut doc, kinds));
    }
    for section in &doc.document().sections {
        println!("{:#?}", section.paragraphs);
    }
    for page in 0..doc.page_count() {
        println!("page {page}\n{}", random_edits::page(&doc, page));
    }
}

/// What the engine did, in the order of `WORK`.
fn work() -> [u64; 7] {
    [
        counters::WorkCounters::current().typeset_paragraphs,
        counters::thread_paragraphs_normalized(),
        counters::thread_body_paragraphs_composed(),
        counters::thread_paragraphs_broken(),
        counters::thread_tables_measured(),
        counters::WorkCounters::current().cell_unit_paragraphs,
        counters::thread_styles_resolved(),
    ]
}
const WORK: [&str; 7] = [
    "laid out",
    "normalized",
    "composed",
    "broken",
    "tables",
    "cell units",
    "styles",
];

struct Clock {
    steps: BTreeMap<usize, (String, Vec<f64>, [u64; 7])>,
    next: usize,
}

impl Clock {
    fn time<T>(&mut self, name: &str, act: impl FnOnce() -> T) -> T {
        let before = work();
        let start = Instant::now();
        let result = act();
        let time = start.elapsed().as_secs_f64() * 1000.0;
        let after = work();
        let entry = self
            .steps
            .entry(self.next)
            .or_insert_with(|| (name.into(), Vec::new(), [0; 7]));
        entry.1.push(time);
        entry.2 = std::array::from_fn(|index| after[index] - before[index]);
        self.next += 1;
        result
    }
}

fn plain(doc: &DocumentCore, section: usize, from: usize) -> usize {
    let paragraphs = &doc.document().sections[section].paragraphs;
    let good = |&index: &usize| {
        paragraphs[index].controls.is_empty() && paragraphs[index].text.chars().count() > 12
    };
    (from..paragraphs.len())
        .find(good)
        .or_else(|| (0..from).rev().find(good))
        .unwrap()
}

/// Plain paragraphs or cells, evenly over the document. Each has the length of its text.
type Places = Vec<(usize, usize, Option<(usize, usize)>, usize)>;

fn places(doc: &DocumentCore, cells: bool) -> Places {
    let mut out = Vec::new();
    for (s, section) in doc.document().sections.iter().enumerate() {
        for (p, para) in section.paragraphs.iter().enumerate() {
            let length = para.text.chars().count();
            if !cells && para.controls.is_empty() && length > 4 {
                out.push((s, p, None, length));
            }
            for (c, control) in para.controls.iter().enumerate() {
                if let (true, Control::Table(table)) = (cells, control) {
                    for (i, cell) in table.cells.iter().enumerate() {
                        let length = cell.paragraphs[0].text.chars().count();
                        if length > 1 {
                            out.push((s, p, Some((c, i)), length));
                        }
                    }
                }
            }
        }
    }
    out
}

/// `formats`: apply these in turns. Without them, write a word.
fn batch(doc: &mut DocumentCore, places: &Places, count: usize, formats: &[&str]) {
    doc.begin_batch_native().unwrap();
    for index in 0..count {
        let at = if count <= places.len() {
            (2 * index + 1) * places.len() / (2 * count)
        } else {
            index % places.len()
        };
        let (s, p, cell, _) = places[at];
        let _ = match cell {
            Some((c, i)) if !formats.is_empty() => {
                let format = formats[index % formats.len()];
                doc.apply_char_format_in_cell_native(s, p, c, i, 0, 0, 1, format)
            }
            Some((c, i)) => doc.insert_text_in_cell_native(s, p, c, i, 0, 1, "수정 "),
            None if !formats.is_empty() => {
                doc.apply_char_format_native(s, p, 0, 3, formats[index % formats.len()])
            }
            None => doc.insert_text_native(s, p, 1, "수정 "),
        };
    }
    doc.end_batch_native().unwrap();
}

/// Each of `people` types, makes a table, writes in it, adds a row, puts in a picture, deletes both and pastes.
fn mixed(doc: &mut DocumentCore, places: &Places, people: usize) {
    let picture = std::fs::read("samples/images/san-serif.jpg").unwrap();
    doc.begin_batch_native().unwrap();
    // From the end to the start, so that no edit moves the place of the next person.
    for step in 0..9 {
        for person in (0..people).rev() {
            let (s, p, ..) = places[(2 * person + 1) * places.len() / (2 * people)];
            // The steps before it left `person` more tables in the paragraphs before this place, at most.
            let paragraphs = &doc.document().sections[s].paragraphs;
            let table = (p..paragraphs.len()).find_map(|p| {
                let of = |control: &Control| matches!(control, Control::Table(_));
                paragraphs[p].controls.iter().position(of).map(|c| (p, c))
            });
            let drawn = (p..paragraphs.len()).find_map(|p| {
                let of = |control: &Control| matches!(control, Control::Picture(_));
                paragraphs[p].controls.iter().position(of).map(|c| (p, c))
            });
            let p = plain(doc, s, p);
            let _ = match (step, table, drawn) {
                (0 | 6, ..) => doc.insert_text_native(s, p, 2, "가"),
                (1, ..) => doc.split_paragraph_native(s, p, 3, None),
                (2, ..) => doc.create_table_native(s, p, 2, 8, 4),
                (3, Some((p, c)), _) => doc.insert_text_in_cell_native(s, p, c, 0, 0, 0, "가"),
                (4, Some((p, c)), _) => doc.insert_table_row_native(s, p, c, 0, true),
                (5, ..) => doc.insert_picture_native(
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
                ),
                (7, _, Some((p, c))) => doc.delete_picture_control_native(s, p, c),
                (8, Some((p, c)), _) => doc.delete_table_control_native(s, p, c),
                _ => continue,
            };
        }
    }
    doc.end_batch_native().unwrap();
}

fn time_cell(doc: &mut DocumentCore, clock: &mut Clock) {
    let cells = places(doc, true);
    let Some(&(s, p, Some((c, i)), _)) = cells.get(cells.len() / 2) else {
        clock.next += 2 + FORMATS.len();
        return;
    };
    doc.insert_text_in_cell_native(s, p, c, i, 0, 1, "가")
        .unwrap();
    clock.time("letter in a cell", || {
        doc.insert_text_in_cell_native(s, p, c, i, 0, 1, "나")
            .unwrap()
    });
    for (name, format) in FORMATS {
        clock.time(&format!("{name} in a cell"), || {
            doc.apply_char_format_in_cell_native(s, p, c, i, 0, 0, 1, format)
                .unwrap()
        });
    }
    clock.time("letter in a cell in the editor", || {
        doc.insert_text_in_cell_native_deferred_pagination(s, p, c, i, 0, 1, "나")
            .unwrap();
        doc.flush_deferred_pagination();
    });
}

fn time(rounds: usize, path: &Path, with_batches: bool) {
    let bytes = std::fs::read(path).unwrap();
    let mut clock = Clock {
        steps: BTreeMap::new(),
        next: 0,
    };
    for _ in 0..rounds {
        clock.next = 0;
        let mut doc = clock.time("open", || DocumentCore::from_bytes(&bytes).unwrap());
        let sections = &doc.document().sections;
        let s = (0..sections.len())
            .max_by_key(|&index| sections[index].paragraphs.len())
            .unwrap();
        let count = sections[s].paragraphs.len();
        let body = &sections[s].paragraphs;
        if !body
            .iter()
            .any(|p| p.controls.is_empty() && p.text.chars().count() > 12)
        {
            time_cell(&mut doc, &mut clock);
            continue;
        }
        let p = plain(&doc, s, count / 2);
        let bold = r#"{"bold":true}"#;
        clock.time("first bold", || {
            doc.apply_char_format_native(s, p, 1, 3, bold).unwrap()
        });
        let q = plain(&doc, s, p + 2);
        for (name, format) in FORMATS {
            clock.time(name, || {
                doc.apply_char_format_native(s, q, 1, 3, format).unwrap()
            });
        }
        doc.insert_text_native(s, p, 2, "가").unwrap();
        clock.time("letter", || doc.insert_text_native(s, p, 3, "나").unwrap());
        clock.time("erase", || doc.delete_text_native(s, p, 3, 1).unwrap());
        clock.time("letter in the editor", || {
            doc.replace_body_text_local_native(s, p, 3, 0, "나")
                .unwrap();
            doc.flush_deferred_pagination();
        });
        clock.time("Return", || {
            doc.split_paragraph_native(s, p, 4, None).unwrap()
        });
        clock.time("join", || doc.merge_paragraph_native(s, p + 1).unwrap());
        time_cell(&mut doc, &mut clock);
        let table = |doc: &DocumentCore, from: usize| {
            let paragraphs = &doc.document().sections[s].paragraphs;
            (from..paragraphs.len())
                .find(|&p| matches!(paragraphs[p].controls.first(), Some(Control::Table(_))))
                .unwrap()
        };
        clock.time("new table", || {
            doc.create_table_native(s, p, 4, 8, 4).unwrap()
        });
        let made = table(&doc, p);
        clock.time("new row", || {
            doc.insert_table_row_native(s, made, 0, 3, true).unwrap()
        });
        clock.time("delete table", || {
            doc.delete_table_control_native(s, made, 0).unwrap()
        });
        let picture = std::fs::read("samples/images/san-serif.jpg").unwrap();
        clock.time("new picture", || {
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
            .unwrap()
        });
        let paragraphs = &doc.document().sections[s].paragraphs;
        let found = (p..paragraphs.len()).find_map(|p| {
            let of = |control: &Control| matches!(control, Control::Picture(_));
            paragraphs[p].controls.iter().position(of).map(|c| (p, c))
        });
        let (at, control) = found.unwrap();
        clock.time("delete picture", || {
            doc.delete_picture_control_native(s, at, control).unwrap()
        });
        let count = doc.document().sections[s].paragraphs.len();
        let (from, to) = (count / 4, (count / 4 + 20).min(count - 1));
        let last = doc.document().sections[s].paragraphs[to]
            .text
            .chars()
            .count();
        doc.copy_selection_native(s, from, 0, to, last).unwrap();
        doc.insert_text_native(s, p, 2, "가").unwrap();
        let before = doc.save_snapshot_native();
        clock.time("paste 20 paragraphs", || {
            doc.paste_internal_native(s, p, 2).unwrap()
        });
        let after = doc.save_snapshot_native();
        clock.time("undo", || doc.restore_snapshot_native(before).unwrap());
        clock.time("redo", || doc.restore_snapshot_native(after).unwrap());
        clock.time("undo again", || {
            doc.restore_snapshot_native(before).unwrap()
        });
        // A format keeps the rules for the saved layout, and a paste turns them off.
        let mut doc = DocumentCore::from_bytes(&bytes).unwrap();
        doc.apply_char_format_native(s, p, 0, 2, FORMATS[2].1)
            .unwrap();
        doc.copy_selection_native(s, from, 0, to, last).unwrap();
        let before = doc.save_snapshot_native();
        for (paste, undo) in [
            ("first paste after a format", "undo it"),
            ("second paste after a format", "undo it too"),
        ] {
            clock.time(paste, || doc.paste_internal_native(s, p, 2).unwrap());
            clock.time(undo, || doc.restore_snapshot_native(before).unwrap());
        }
        drop(doc);
        let bold = [r#"{"bold":true}"#, r#"{"bold":false}"#];
        let all = FORMATS.map(|(_, format)| format);
        for (name, cells, formats) in [
            ("10,000 words", false, [].as_slice()),
            ("10,000 words in cells", true, &[]),
            ("10,000 bold", false, &bold),
            ("10,000 formats of all types", false, &all),
            ("10,000 formats in cells", true, &all),
        ] {
            if !with_batches {
                break;
            }
            let mut doc = DocumentCore::from_bytes(&bytes).unwrap();
            let places = places(&doc, cells);
            if places.is_empty() {
                clock.next += 1;
                continue;
            }
            clock.time(name, || batch(&mut doc, &places, 10_000, formats));
        }
        if with_batches {
            let mut doc = DocumentCore::from_bytes(&bytes).unwrap();
            let places = places(&doc, false);
            clock.time("20 people, one batch", || mixed(&mut doc, &places, 20));
        }
    }
    println!(
        "{}\n{:32}{:>10}  {}",
        path.display(),
        "",
        "ms",
        WORK.join(", ")
    );
    for (name, times, work) in clock.steps.values_mut() {
        times.sort_by(f64::total_cmp);
        let work: Vec<String> = work.iter().map(u64::to_string).collect();
        println!(
            "{name:32}{:10.2}  {}",
            times[times.len() / 2],
            work.join(", ")
        );
    }
}

fn saved(path: &Path, _: usize, options: &Check, out: &mut Vec<String>) {
    let bytes = std::fs::read(path).unwrap();
    let name = path.display().to_string();
    saved_letters::check(&name, &bytes, options.steps, options.pages, out);
}

type Act = fn(&Path, usize, &Check, &mut Vec<String>);

fn lost(path: &Path, _: usize, options: &Check, out: &mut Vec<String>) {
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    let options = lost_letters::Options {
        count: options.steps,
        pages: options.pages,
        visible: options.visible,
        twice: options.twice,
        edits: options.edits.clone(),
    };
    let name = path.display().to_string();
    lost_letters::check(&name, &bytes, &options, out);
}

fn find(place: &Path, found: &mut Vec<PathBuf>) {
    if place.is_file() {
        found.push(place.to_path_buf());
        return;
    }
    for entry in std::fs::read_dir(place).unwrap() {
        let path = entry.unwrap().path();
        let extension = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase());
        if path.is_dir() {
            find(&path, found);
        } else if matches!(extension.as_deref(), Some("hwp" | "hwpx")) {
            found.push(path);
        }
    }
}

fn option(args: &mut Vec<String>, name: &str) -> Option<String> {
    let at = args.iter().position(|arg| arg == name)?;
    args.remove(at);
    Some(args.remove(at))
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let kinds = option(&mut args, "--kinds");
    let every = option(&mut args, "--every").map_or(1, |n| n.parse().unwrap());
    let pages = option(&mut args, "--pages").map_or(u32::MAX, |n| n.parse().unwrap());
    let part = option(&mut args, "--part").map_or((0, 1), |part| {
        let (index, count) = part.split_once('/').unwrap();
        (index.parse().unwrap(), count.parse().unwrap())
    });
    let small = args
        .iter()
        .position(|arg| arg == "--small")
        .map(|at| args.remove(at));
    let visible = args.iter().position(|arg| arg == "--visible");
    let visible = visible.map(|at| args.remove(at)).is_some();
    let twice = args.iter().position(|arg| arg == "--twice");
    let twice = twice.map(|at| args.remove(at)).is_some();
    let edits = kinds.iter().filter(|_| args[0] == "lost");
    let edits = edits.flat_map(|names| names.split(','));
    let mut edits: Vec<_> = edits
        .map(|name| {
            let known = |edit: &lost_letters::Edit| format!("{edit:?}") == name;
            lost_letters::ALL.into_iter().find(known).unwrap()
        })
        .collect();
    if edits.is_empty() {
        edits.extend(lost_letters::ALL);
    }
    let kinds = kinds.filter(|_| args[0] != "lost");
    let kinds = kinds.map_or(ALL.to_vec(), |names| {
        let known = |name: &str| ALL.into_iter().find(|kind| format!("{kind:?}") == name);
        names.split(',').map(|name| known(name).unwrap()).collect()
    });
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["saved" | "lost", steps, places @ ..] | ["check" | "undo", _, steps, places @ ..]
            if !places.is_empty() =>
        {
            let (act, seeds): (Act, _) = match words[0] {
                "saved" => (saved, "1"),
                "lost" => (lost, "1"),
                "undo" => (undo, words[1]),
                _ => (check, words[1]),
            };
            let options = Check {
                visible,
                twice,
                edits,
                seeds: seeds.parse().unwrap(),
                steps: steps.parse().unwrap(),
                every,
                pages,
                kinds,
            };
            let mut files = Vec::new();
            for place in places {
                find(Path::new(place), &mut files);
            }
            files.sort();
            let files: Vec<_> = files.into_iter().skip(part.0).step_by(part.1).collect();
            std::panic::set_hook(Box::new(|_| {}));
            let next = AtomicUsize::new(0);
            std::thread::scope(|scope| {
                for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) {
                    std::thread::Builder::new()
                        .stack_size(64 << 20)
                        .spawn_scoped(scope, || loop {
                            let index = next.fetch_add(1, Ordering::Relaxed);
                            let Some(path) = files.get(index / options.seeds) else {
                                break;
                            };
                            let mut lines = Vec::new();
                            let seed = index % options.seeds;
                            let done = catch_unwind(AssertUnwindSafe(|| {
                                act(path, seed, &options, &mut lines)
                            }));
                            if done.is_err() {
                                lines.push(format!("{}\t{seed}\tpanic", path.display()));
                            }
                            let mut out = std::io::stdout().lock();
                            for line in lines {
                                writeln!(out, "{line}").unwrap();
                            }
                        })
                        .unwrap();
                }
            });
        }
        ["show", seed, step, file] => {
            let (seed, step) = (seed.parse().unwrap(), step.parse().unwrap());
            show(Path::new(file), seed, step, &kinds);
        }
        ["time", rounds, files @ ..] if !files.is_empty() => {
            for path in files {
                time(rounds.parse().unwrap(), Path::new(path), small.is_none());
            }
        }
        _ => eprintln!("edits check|undo SEEDS STEPS PLACE...  |  edits saved LETTERS PLACE...  |  edits lost COUNT PLACE...  |  edits show SEED STEP FILE  |  edits time ROUNDS FILE..."),
    }
}
