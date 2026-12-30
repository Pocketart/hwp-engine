//! Opens and saves documents, to compare two builds of the engine.
//!
//!   files check DIRECTORY...      one line for each document: a hash of all that it opens and saves
//!   files time ROUNDS FILE...     the median time of each step in milliseconds
//!
//! The lines of `check` are equal in two builds if the documents, their pages and the content of the saved files are
//! equal. The size of a saved file and the way that it compresses an entry are not a part of the hash.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use rhwp::DocumentCore;

/// FNV-1a with 64 bits. It is the same in each build and needs no library.
struct Hash(u64);

/// A hash of the debug text of a value. The properties of a form have no fixed order in this text.
struct DebugHash {
    hash: Hash,
    has_form: bool,
}

impl Hash {
    fn of(bytes: &[u8]) -> u64 {
        let mut hash = Self(0xcbf2_9ce4_8422_2325);
        hash.add(bytes);
        hash.0
    }

    fn add(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

impl std::fmt::Write for DebugHash {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        self.hash.add(text.as_bytes());
        self.has_form |= text == "FormObject";
        Ok(())
    }
}

/// `json` has fewer fields, but its order is fixed.
fn debug_hash(value: &impl std::fmt::Debug, json: impl Fn() -> Vec<u8>) -> u64 {
    let mut out = DebugHash {
        hash: Hash(0xcbf2_9ce4_8422_2325),
        has_form: false,
    };
    std::fmt::write(&mut out, format_args!("{value:?}")).unwrap();
    if out.has_form {
        Hash::of(&json())
    } else {
        out.hash.0
    }
}

/// The sections, the styles and the content of the images. Not the place where an image is kept.
fn document(doc: &DocumentCore) -> String {
    let document = doc.document();
    let mut images = Hash(0xcbf2_9ce4_8422_2325);
    for image in &document.bin_data_content {
        images.add(&image.id.to_le_bytes());
        images.add(image.extension.as_bytes());
        images.add(&Hash::of(&image.data.load()).to_le_bytes());
    }
    let sections = debug_hash(&document.sections, || {
        let sections: Vec<_> = document
            .sections
            .iter()
            .map(|section| (&section.section_def, &section.paragraphs))
            .collect();
        serde_json::to_vec(&sections).unwrap()
    });
    format!(
        "pages {} sections {sections:016x} styles {:016x} images {:016x}",
        doc.page_count(),
        debug_hash(
            &(
                &document.doc_info.char_shapes,
                &document.doc_info.para_shapes,
                &document.doc_info.styles,
                &document.doc_info.border_fills,
                &document.doc_info.font_faces,
                &document.doc_info.numberings,
                &document.doc_info.bullets,
                &document.doc_info.tab_defs,
            ),
            Vec::new
        ),
        images.0
    )
}

fn hwpx_content(bytes: &[u8]) -> BTreeMap<String, u64> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    (0..zip.len())
        .map(|index| {
            let mut entry = zip.by_index(index).unwrap();
            let name = entry.name().unwrap().into_owned();
            let mut content = Vec::new();
            entry.read_to_end(&mut content).unwrap();
            (name, Hash::of(&content))
        })
        .collect()
}

fn hwp_content(bytes: &[u8]) -> BTreeMap<String, u64> {
    let mut file = cfb::CompoundFile::open(Cursor::new(bytes)).unwrap();
    let paths: Vec<PathBuf> = file
        .walk()
        .filter(|entry| entry.is_stream())
        .map(|entry| entry.path().to_path_buf())
        .collect();
    paths
        .into_iter()
        .map(|path| {
            let mut stored = Vec::new();
            file.open_stream(&path)
                .unwrap()
                .read_to_end(&mut stored)
                .unwrap();
            let mut content = Vec::new();
            let inflated = flate2::read::DeflateDecoder::new(stored.as_slice())
                .read_to_end(&mut content)
                .is_ok_and(|size| size > 0);
            (
                path.to_string_lossy().into_owned(),
                Hash::of(if inflated { &content } else { &stored }),
            )
        })
        .collect()
}

fn saved(bytes: Result<Vec<u8>, String>, content: fn(&[u8]) -> BTreeMap<String, u64>) -> String {
    let bytes = match bytes {
        Ok(bytes) => bytes,
        Err(error) => return format!("not saved: {error}"),
    };
    let content = content(&bytes);
    let opened = match DocumentCore::from_bytes(&bytes) {
        Ok(doc) => document(&doc),
        Err(error) => format!("not opened: {error}"),
    };
    let parts: Vec<String> = content
        .iter()
        .map(|(name, hash)| format!("{name}={hash:016x}"))
        .collect();
    format!("{opened} [{}]", parts.join(" "))
}

fn check(path: &Path) -> String {
    let bytes = std::fs::read(path).unwrap();
    let result = std::panic::catch_unwind(|| {
        let doc = match DocumentCore::from_bytes(&bytes) {
            Ok(doc) => doc,
            Err(error) => return format!("not opened: {error}"),
        };
        format!(
            "{}\thwp: {}\thwpx: {}",
            document(&doc),
            saved(
                doc.export_hwp_with_adapter().map_err(|e| e.to_string()),
                hwp_content
            ),
            saved(
                doc.export_hwpx_native().map_err(|e| e.to_string()),
                hwpx_content
            )
        )
    });
    let text = result.unwrap_or_else(|_| "panic".into());
    format!("{}\t{}", path.display(), text.replace('\n', " "))
}

fn find(directory: &Path, found: &mut Vec<PathBuf>) {
    if directory.is_file() {
        found.push(directory.to_path_buf());
        return;
    }
    for entry in std::fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let extension = path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase());
        if path.is_dir() {
            find(&path, found);
        } else if matches!(extension.as_deref(), Some("hwp" | "hwpx" | "hml")) {
            found.push(path);
        }
    }
}

fn median(times: &mut [f64]) -> f64 {
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

fn time(rounds: usize, path: &Path) {
    let bytes = std::fs::read(path).unwrap();
    let mut steps: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    let mut sizes = [0; 2];
    for _ in 0..rounds {
        let mut step = |name, start: Instant| {
            let time = start.elapsed().as_secs_f64() * 1000.0;
            steps.entry(name).or_default().push(time);
        };
        let start = Instant::now();
        let parsed = rhwp::parse_document(&bytes).unwrap();
        step("1 parse", start);
        drop(parsed);
        let start = Instant::now();
        let doc = DocumentCore::from_bytes(&bytes).unwrap();
        step("2 open", start);
        let start = Instant::now();
        sizes[0] = doc.export_hwp_with_adapter().unwrap().len();
        step("3 save HWP", start);
        let start = Instant::now();
        doc.export_hwp_with_adapter().unwrap();
        step("4 save HWP again", start);
        drop(doc);
        let doc = DocumentCore::from_bytes(&bytes).unwrap();
        let start = Instant::now();
        sizes[1] = doc.export_hwpx_native().unwrap().len();
        step("5 save HWPX", start);
        let start = Instant::now();
        doc.export_hwpx_native().unwrap();
        step("6 save HWPX again", start);
    }
    let times: Vec<String> = steps
        .iter_mut()
        .map(|(name, times)| format!("{}: {:.1}", &name[2..], median(times)))
        .collect();
    println!(
        "{}\t{}\tbytes: {} HWP {} HWPX {}",
        path.display(),
        times.join("\t"),
        bytes.len(),
        sizes[0],
        sizes[1]
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((mode, paths)) if mode == "check" => {
            let mut files = Vec::new();
            for path in paths {
                find(Path::new(path), &mut files);
            }
            files.sort();
            // The panics are in the output.
            std::panic::set_hook(Box::new(|_| {}));
            let next = AtomicUsize::new(0);
            std::thread::scope(|scope| {
                for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) {
                    std::thread::Builder::new()
                        .stack_size(64 << 20)
                        .spawn_scoped(scope, || {
                            while let Some(path) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                                let line = check(path);
                                writeln!(std::io::stdout().lock(), "{line}").unwrap();
                            }
                        })
                        .unwrap();
                }
            });
        }
        Some((mode, rest)) if mode == "time" && rest.len() > 1 => {
            let rounds = rest[0].parse().unwrap();
            for path in &rest[1..] {
                time(rounds, Path::new(path));
            }
        }
        _ => eprintln!("files check DIRECTORY...  |  files time ROUNDS FILE..."),
    }
}
