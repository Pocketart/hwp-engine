//! The engine hashes a section to know if its original bytes are still correct. Opening a file
//! makes this hash one time for each section.

use rhwp::diagnostics::file_counters::thread_section_hashes;
use rhwp::serializer::serialize_hwp;
use rhwp::DocumentCore;

const FILES: [&str; 4] = [
    "samples/k-water-rfp-2024.hwp",
    "samples/exam_kor.hwp",
    "samples/hwpx/exam_kor.hwpx",
    "samples/hwpx/2026_oss_rst.hwpx",
];

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

fn counted<T>(work: impl FnOnce() -> T) -> (T, u64) {
    let before = thread_section_hashes();
    let result = work();
    (result, thread_section_hashes() - before)
}

fn section_stream(hwp: &[u8], section: u32) -> Vec<u8> {
    let mut file = rhwp::parser::cfb_reader::CfbReader::open(hwp).unwrap();
    file.read_body_text_section(section, true, false).unwrap()
}

#[test]
fn opening_a_file_hashes_each_section_one_time() {
    for path in FILES {
        let (doc, hashes) = counted(|| open(path));
        assert_eq!(hashes, doc.document().sections.len() as u64, "{path}");
    }
}

#[test]
fn a_section_that_changed_in_the_model_is_written_again() {
    let mut doc = open(FILES[0]);
    let original = section_stream(&std::fs::read(FILES[0]).unwrap(), 1);
    let unchanged = serialize_hwp(doc.document()).unwrap();
    assert_eq!(section_stream(&unchanged, 1), original);

    let section = &mut doc.document_mut().sections[1];
    let para = section
        .paragraphs
        .iter_mut()
        .find(|para| para.text.contains(|ch: char| ch.is_alphabetic()))
        .unwrap();
    let old = para.text.chars().find(|ch| ch.is_alphabetic()).unwrap();
    para.text = para.text.replacen(old, "힣", 1);
    let text = para.text.clone();
    assert!(section.raw_stream.is_some(), "only the model changes");

    let saved = serialize_hwp(doc.document()).unwrap();
    assert_ne!(section_stream(&saved, 1), original);
    assert_eq!(section_stream(&saved, 0), section_stream(&unchanged, 0));
    let again = DocumentCore::from_bytes(&saved).unwrap();
    assert!(again.document().sections[1]
        .paragraphs
        .iter()
        .any(|para| para.text == text));
}
