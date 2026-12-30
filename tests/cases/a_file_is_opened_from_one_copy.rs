//! A parser copies a file one time, and it reads each part of an HWPX file one time.

use rhwp::diagnostics::file_counters::{thread_files_copied, thread_xml_passes};

/// Files with images. The second one also has an OLE object, and the last one has a chart.
const FILES: [&str; 5] = [
    "samples/hwpx/exam_kor.hwpx",
    "samples/hwpx/143E433F503322BD33.hwpx",
    "samples/20250130-hongbo.hwp",
    "samples/exam_kor.hwp",
    "samples/chart/가로막대형/누적가로막대형.hwp",
];

fn counted<T>(counter: fn() -> u64, work: impl FnOnce() -> T) -> (T, u64) {
    let before = counter();
    let result = work();
    (result, counter() - before)
}

#[test]
fn the_parser_and_the_images_share_one_copy_of_the_file() {
    for path in FILES {
        let data = std::fs::read(path).unwrap();
        let (images, copies) = counted(thread_files_copied, || {
            let doc = rhwp::parse_document(&data).unwrap();
            let images = doc.bin_data_content.iter();
            images.filter(|item| !item.data.load().is_empty()).count()
        });
        assert!(images > 0, "{path}: the file must have an image");
        assert_eq!(copies, 1, "{path}");
    }
}

#[test]
fn a_header_and_a_section_are_read_one_time() {
    // The sections are small, thus one thread reads all of them and counts its passes. They have master pages.
    let data = std::fs::read("samples/hwpx/exam_kor.hwpx").unwrap();
    let (doc, passes) = counted(thread_xml_passes, || rhwp::parse_document(&data).unwrap());
    assert!(!doc.sections[0].section_def.master_pages.is_empty());
    assert_eq!(passes, 1 + doc.sections.len() as u64);
}
