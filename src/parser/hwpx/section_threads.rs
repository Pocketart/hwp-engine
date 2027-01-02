//! Read the sections of a package in parallel, if the program has threads. A browser reads them one after the other.

use std::sync::{Mutex, MutexGuard};

use super::reader::HwpxReader;

#[cfg(not(target_arch = "wasm32"))]
use super::section::{DefaultParaShapeScope, Hwp3OriginSourceGuard, Hwp5OriginSourceGuard};

#[cfg(not(target_arch = "wasm32"))]
use super::utils::RatioAlphaGuard;
use super::HwpxError;

/// The facts of the package that the section parser keeps in the state of its thread. Each thread needs all of them.
#[derive(Clone, Copy)]
pub(super) struct SectionContext {
    pub(super) ratio_alpha: bool,
    pub(super) default_para_shape_id: Option<u16>,
    pub(super) hwp5_origin: bool,
    pub(super) paragraph_axis: bool,
    pub(super) hwp3_origin: bool,
}

impl SectionContext {
    /// Do the work with these facts. The second value says whether a paragraph used the default shape.
    #[cfg(not(target_arch = "wasm32"))]
    fn run<T>(self, work: impl FnOnce() -> T) -> (T, bool) {
        let _ratio_alpha = RatioAlphaGuard::set(self.ratio_alpha);
        let default_para_shape = DefaultParaShapeScope::enter(self.default_para_shape_id);
        let _hwp5_origin = Hwp5OriginSourceGuard::set(self.hwp5_origin, self.paragraph_axis);
        let _hwp3_origin = Hwp3OriginSourceGuard::set(self.hwp3_origin);
        let result = work();
        (result, default_para_shape.used())
    }
}

/// How many threads read the sections. A thread starts in less than a tenth of a millisecond, thus a small file needs one.
pub(super) fn thread_count(reader: &mut HwpxReader, section_files: &[String]) -> usize {
    const LARGE_FILE: usize = 1024 * 1024;
    const MOST_THREADS: usize = 8;
    if cfg!(target_arch = "wasm32") || section_files.len() < 2 {
        return 1;
    }
    let size: usize = section_files
        .iter()
        .filter_map(|path| {
            reader
                .file_size_limited(path, super::reader::MAX_XML_SIZE)
                .ok()
        })
        .sum();
    if size < LARGE_FILE {
        return 1;
    }
    std::thread::available_parallelism()
        .map_or(1, |threads| threads.get())
        .min(section_files.len())
        .min(MOST_THREADS)
}

/// Read each section file and call `parse` with its XML. The results have the order of the files. The last value says
/// whether another thread used the default paragraph shape.
///
/// After an error, no thread starts another file. All files before the one with the error have a result.
pub(super) fn read_sections<T: Send>(
    reader: &mut HwpxReader,
    section_files: &[String],
    threads: usize,
    context: SectionContext,
    parse: impl Fn(&str, String) -> Result<T, HwpxError> + Sync,
) -> (Vec<Result<T, HwpxError>>, bool) {
    // One lock for the reader and for the next file: the files share a limit, thus they are read in their order.
    let source = Mutex::new((reader, section_files.iter().enumerate()));
    let lock = || -> MutexGuard<'_, _> { source.lock().unwrap_or_else(|e| e.into_inner()) };
    let work = || {
        let mut results = Vec::new();
        loop {
            let (index, path, xml) = {
                let mut source = lock();
                let Some((index, path)) = source.1.next() else {
                    break;
                };
                (index, path, source.0.read_file(path))
            };
            let result = xml.and_then(|xml| parse(path, xml));
            if result.is_err() {
                lock().1 = [].iter().enumerate();
            }
            results.push((index, result));
        }
        results
    };

    #[cfg(target_arch = "wasm32")]
    let (mut results, used) = {
        let _ = (threads, context);
        (work(), false)
    };
    #[cfg(not(target_arch = "wasm32"))]
    let (mut results, used) = std::thread::scope(|scope| {
        // A nested table needs as much stack here as in the first thread. If a thread does not start, the others do its work.
        let others: Vec<_> = (1..threads)
            .filter_map(|_| {
                std::thread::Builder::new()
                    .stack_size(8 * 1024 * 1024)
                    .spawn_scoped(scope, || context.run(work))
                    .ok()
            })
            .collect();
        let mut results = work();
        let mut used = false;
        for thread in others {
            let (other, used_there) = thread
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
            results.extend(other);
            used |= used_there;
        }
        (results, used)
    });
    results.sort_unstable_by_key(|(index, _)| *index);
    (
        results.into_iter().map(|(_, result)| result).collect(),
        used,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::hwpx::section::parse_hwpx_section;

    const SECTIONS: &str = "/samples/hwpx/rural-administration/rda-administration-2026.hwpx";

    fn sample() -> Vec<u8> {
        std::fs::read(format!("{}{SECTIONS}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    fn files(count: usize) -> Vec<String> {
        (0..count)
            .map(|i| format!("Contents/section{i}.xml"))
            .collect()
    }

    const CONTEXT: SectionContext = SectionContext {
        ratio_alpha: false,
        default_para_shape_id: Some(7),
        hwp5_origin: false,
        paragraph_axis: false,
        hwp3_origin: false,
    };

    #[test]
    fn each_thread_knows_the_facts_of_the_package() {
        let mut reader = HwpxReader::open(&sample()).unwrap();
        let both_started = std::sync::Barrier::new(2);
        let first_thread = std::thread::current().id();
        let (results, used) = read_sections(&mut reader, &files(2), 2, CONTEXT, |path, _| {
            both_started.wait();
            let other = std::thread::current().id() != first_thread;
            // Only the other thread has a paragraph without a reference to a shape.
            let paragraph = if other { "<hp:p></hp:p>" } else { "" };
            let section = parse_hwpx_section(&format!("<hs:sec>{paragraph}</hs:sec>"))?;
            let shape = section.paragraphs.first().map(|p| p.para_shape_id);
            assert_eq!(shape, other.then_some(7));
            Ok(path.to_string())
        });
        let paths: Vec<_> = results.into_iter().map(Result::unwrap).collect();
        assert_eq!(paths, files(2));
        assert!(
            used,
            "the shape that another thread used must be in the document"
        );
    }

    #[test]
    fn the_first_error_is_at_its_place() {
        let mut reader = HwpxReader::open(&sample()).unwrap();
        for threads in [1, 4] {
            let (results, _) =
                read_sections(&mut reader, &files(11), threads, CONTEXT, |path, _| {
                    if path.ends_with("section3.xml") {
                        return Err(HwpxError::XmlError(path.into()));
                    }
                    Ok(())
                });
            assert!(results[..3].iter().all(Result::is_ok), "{threads} threads");
            assert!(results[3].is_err(), "{threads} threads");
        }
    }

    #[test]
    fn a_small_file_and_a_file_with_one_section_need_one_thread() {
        let mut reader = HwpxReader::open(&sample()).unwrap();
        assert_eq!(thread_count(&mut reader, &files(1)), 1);
        assert_eq!(
            thread_count(
                &mut reader,
                &["Contents/content.hpf".into(), "version.xml".into()]
            ),
            1
        );
        assert!(thread_count(&mut reader, &files(11)) <= 8);
    }
}
