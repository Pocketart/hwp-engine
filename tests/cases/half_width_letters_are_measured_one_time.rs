//! When a file is opened, the engine looks for half-width ASCII letters in old Korean fonts. It
//! measures only paragraphs with such a letter, and each letter with its format one time.

use std::collections::HashSet;

use rhwp::diagnostics::file_counters::thread_letters_measured_for_half_width;
use rhwp::DocumentCore;

/// Opens the file. Gives the number of measured letters, the number of different pairs of letter
/// and format, and the number of all letters in body paragraphs with two or more lines.
fn open(path: &str) -> (u64, u64, u64) {
    let bytes = std::fs::read(path).unwrap();
    let before = thread_letters_measured_for_half_width();
    let doc = DocumentCore::from_bytes(&bytes).unwrap();
    let measured = thread_letters_measured_for_half_width() - before;
    let mut pairs = HashSet::new();
    let mut letters = 0;
    for para in doc.document().sections.iter().flat_map(|s| &s.paragraphs) {
        if para.line_segs.len() > 1 {
            for (index, ch) in para.text.chars().enumerate() {
                pairs.insert((ch, para.char_shape_id_at(index).unwrap_or(0)));
                letters += 1;
            }
        }
    }
    (measured, pairs.len() as u64, letters)
}

#[test]
fn a_document_without_such_a_letter_causes_no_measurement() {
    let (measured, _, letters) = open("samples/k-water-rfp-2024.hwp");
    assert!(letters > 8000);
    assert_eq!(measured, 0);
}

#[test]
fn a_letter_with_one_format_is_measured_one_time() {
    for path in ["samples/exam_kor.hwp", "samples/SO-SUEOP.hwpx"] {
        let (measured, pairs, letters) = open(path);
        assert!(measured > 0, "{path}");
        assert!(measured <= pairs, "{path}: {measured} of {pairs}");
        assert!(pairs * 4 < letters, "{path}: many letters occur again");
    }
}
