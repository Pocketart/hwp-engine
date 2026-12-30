//! A save as HWPX copies the compressed data of an unchanged image. The engine decompresses the
//! image one time to check it, and not again in later saves.

use std::io::{Cursor, Read, Write};

use rhwp::diagnostics::file_counters::thread_images_decompressed;
use rhwp::model::bin_data::BinDataBytes;
use rhwp::serializer::{serialize_hwpx_with_report, ContentLossReason, SerializedDocument};
use rhwp::DocumentCore;

fn open(bytes: &[u8]) -> DocumentCore {
    DocumentCore::from_bytes(bytes).unwrap()
}

fn read(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap()
}

/// Saves the document. Gives the file and the number of images that the save decompressed.
fn save(doc: &DocumentCore) -> (SerializedDocument, u64) {
    let before = thread_images_decompressed();
    let saved = serialize_hwpx_with_report(doc.document()).unwrap();
    (saved, thread_images_decompressed() - before)
}

/// The files of the package in `BinData/`: name, compressed data and content.
fn images(hwpx: &[u8]) -> Vec<(String, Vec<u8>, Option<Vec<u8>>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(hwpx)).unwrap();
    let mut found = Vec::new();
    for index in 0..zip.len() {
        let mut stored = Vec::new();
        let mut entry = zip.by_index_raw(index).unwrap();
        let name = entry.name().unwrap().into_owned();
        entry.read_to_end(&mut stored).unwrap();
        drop(entry);
        if name.starts_with("BinData/") {
            let mut content = Vec::new();
            let read = zip.by_index(index).unwrap().read_to_end(&mut content);
            found.push((name, stored, read.ok().map(|_| content)));
        }
    }
    found
}

/// The same package with other bytes in the compressed data of the entry `name`.
fn with_changed_data(hwpx: &[u8], name: &str, change: impl Fn(&mut [u8])) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(hwpx)).unwrap();
    let entry = zip.by_name(name).unwrap();
    let start = entry.data_start().unwrap() as usize;
    let end = start + entry.compressed_size() as usize;
    drop(entry);
    let mut changed = hwpx.to_vec();
    change(&mut changed[start..end]);
    changed
}

#[test]
fn the_first_save_checks_each_image_and_later_saves_do_not() {
    for path in ["samples/exam_kor.hwp", "samples/hwpx/exam_kor.hwpx"] {
        let doc = open(&read(path));
        let count = doc.document().bin_data_content.len() as u64;
        let (first, checked) = save(&doc);
        assert!(
            count > 0 && checked <= count,
            "{path}: {checked} of {count}"
        );
        assert!(checked > 0, "{path}: a damaged image must be found");
        let (second, checked_again) = save(&doc);
        assert_eq!(checked_again, 0, "{path}");
        assert!(first.bytes() == second.bytes(), "{path}");
        assert!(first.content_loss().is_empty(), "{path}");
        for (name, _, content) in images(first.bytes()) {
            assert!(content.is_some(), "{path}: {name}");
        }
    }
}

#[test]
fn a_changed_image_is_saved_with_its_new_content() {
    for path in ["samples/exam_kor.hwp", "samples/hwpx/exam_kor.hwpx"] {
        let mut doc = open(&read(path));
        drop(save(&doc));
        let new = b"not the old image".repeat(20);
        doc.document_mut().bin_data_content[0].data = BinDataBytes::Loaded(new.clone());
        let (saved, _) = save(&doc);
        assert!(images(saved.bytes())
            .iter()
            .any(|(_, _, content)| content.as_deref() == Some(new.as_slice())));
    }
}

#[test]
fn a_damaged_image_of_an_hwpx_file_is_reported_in_each_save() {
    let (healthy, _) = save(&open(&read("samples/hwpx/exam_kor.hwpx")));
    let (name, stored, _) = images(healthy.bytes())
        .into_iter()
        .max_by_key(|(_, stored, _)| stored.len())
        .unwrap();
    assert!(stored.len() > 100);
    let damaged = with_changed_data(healthy.bytes(), &name, |data| {
        let middle = data.len() / 2;
        data[middle..middle + 8].fill(0xA5);
    });
    let doc = open(&damaged);
    let (first, _) = save(&doc);
    let (second, _) = save(&doc);
    assert!(first.bytes() == second.bytes());
    for saved in [&first, &second] {
        let losses = saved.content_loss().losses();
        assert_eq!(losses.len(), 1);
        assert_eq!(
            losses[0].reason,
            ContentLossReason::ResourceReadFailedOrLimitExceeded
        );
        let saved = images(saved.bytes());
        let image = saved.iter().find(|(found, ..)| *found == name).unwrap();
        assert_eq!(image.2.as_deref(), Some([].as_slice()));
        assert_eq!(saved.len(), images(healthy.bytes()).len());
    }
}

#[test]
fn a_wrong_size_in_the_file_is_not_believed() {
    let mut hwpx = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let (healthy, _) = save(&open(&read("samples/hwpx/exam_kor.hwpx")));
    // The first entry must stay without compression, and the image gets content without a pattern.
    let mut source = zip::ZipArchive::new(Cursor::new(healthy.bytes())).unwrap();
    let name = images(healthy.bytes())[0].0.clone();
    for index in 0..source.len() {
        let entry = source.by_index_raw(index).unwrap();
        if entry.name().unwrap() == name.as_str() {
            drop(entry);
            hwpx.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
                .unwrap();
            hwpx.write_all(&b"0123456789".repeat(1000)).unwrap();
        } else {
            hwpx.raw_copy_file(entry).unwrap();
        }
    }
    let mut hwpx = hwpx.finish().unwrap().into_inner();
    // The size of the content is 10000 in the central directory. Write 9999 there.
    let directory = hwpx
        .windows(4 + 46 + name.len())
        .rposition(|found| {
            found[..4] == *b"PK\x01\x02" && found[46..46 + name.len()] == *name.as_bytes()
        })
        .unwrap();
    assert_eq!(
        hwpx[directory + 24..directory + 28],
        10_000u32.to_le_bytes()
    );
    hwpx[directory + 24..directory + 28].copy_from_slice(&9_999u32.to_le_bytes());

    let (saved, _) = save(&open(&hwpx));
    let saved = images(saved.bytes());
    let image = saved.iter().find(|(found, ..)| *found == name).unwrap();
    let content = image.2.as_deref().unwrap();
    assert!(content.is_empty() || content == b"0123456789".repeat(1000));
}

#[test]
fn an_ole_object_keeps_the_size_before_its_content() {
    let doc = open(&read("samples/한셀OLE.hwpx"));
    assert!(doc
        .document()
        .bin_data_content
        .iter()
        .any(|content| content.extension.eq_ignore_ascii_case("ole")));
    let (first, _) = save(&doc);
    let (second, _) = save(&doc);
    assert!(first.bytes() == second.bytes());
    for (name, _, content) in images(first.bytes()) {
        let content = content.unwrap();
        if name.ends_with(".ole") {
            assert_eq!(
                content[..4],
                (content.len() as u32 - 4).to_le_bytes(),
                "{name}"
            );
            assert_eq!(content[4..8], [0xD0, 0xCF, 0x11, 0xE0], "{name}");
        }
    }
}
