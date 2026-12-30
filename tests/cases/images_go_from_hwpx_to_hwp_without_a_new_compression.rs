//! A save of an HWPX document as HWP or HWPX does not compress an image again. The engine decompresses an image at
//! most one time, to find damaged data.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use rhwp::diagnostics::file_counters::thread_images_decompressed;
use rhwp::model::bin_data::{BinDataBytes, BinDataCompression, BinDataType};
use rhwp::DocumentCore;

const KOREAN_EXAM: &str = "samples/hwpx/exam_kor.hwpx";
const REPORT: &str = "samples/hwpx/rural-administration/rda-administration-2026.hwpx";

fn read(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap()
}

fn open(bytes: &[u8]) -> DocumentCore {
    DocumentCore::from_bytes(bytes).unwrap()
}

fn images(doc: &DocumentCore) -> Vec<(String, Vec<u8>)> {
    doc.document()
        .bin_data_content
        .iter()
        .map(|image| (image.extension.to_ascii_lowercase(), image.data.load()))
        .collect()
}

/// Name, compression, compressed data and content of each entry.
fn entries(hwpx: &[u8]) -> HashMap<String, (zip::CompressionMethod, Vec<u8>, Option<Vec<u8>>)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(hwpx)).unwrap();
    (0..zip.len())
        .map(|index| {
            let mut entry = zip.by_index_raw(index).unwrap();
            let (name, method) = (entry.name().unwrap().into_owned(), entry.compression());
            let mut stored = Vec::new();
            entry.read_to_end(&mut stored).unwrap();
            drop(entry);
            let mut content = Vec::new();
            let read = zip.by_index(index).unwrap().read_to_end(&mut content);
            (name, (method, stored, read.ok().map(|_| content)))
        })
        .collect()
}

fn hwp_streams(hwp: &[u8]) -> Vec<Vec<u8>> {
    let mut file = cfb::CompoundFile::open(Cursor::new(hwp)).unwrap();
    let paths: Vec<_> = file
        .walk()
        .filter(|entry| entry.is_stream() && entry.path().starts_with("/BinData"))
        .map(|entry| entry.path().to_path_buf())
        .collect();
    paths
        .iter()
        .map(|path| {
            let mut stored = Vec::new();
            file.open_stream(path)
                .unwrap()
                .read_to_end(&mut stored)
                .unwrap();
            stored
        })
        .collect()
}

#[test]
fn an_hwp_file_gets_the_compressed_data_of_the_hwpx_file() {
    let source = read(KOREAN_EXAM);
    let doc = open(&source);
    let count = doc.document().bin_data_content.len() as u64;
    let before = thread_images_decompressed();
    let hwp = doc.export_hwp_with_adapter().unwrap();
    let first = thread_images_decompressed() - before;
    assert!(first <= count, "{first} of {count}");
    let again = doc.export_hwp_with_adapter().unwrap();
    assert_eq!(thread_images_decompressed() - before, first);
    assert!(hwp == again);

    let streams = hwp_streams(&hwp);
    let source = entries(&source);
    let compressed: Vec<_> = source
        .iter()
        .filter(|(name, _)| name.starts_with("BinData/"))
        .filter(|(_, (method, ..))| *method == zip::CompressionMethod::Deflated)
        .collect();
    assert!(compressed.len() > 20);
    for (name, (_, stored, _)) in compressed {
        assert!(streams.contains(stored), "{name}");
    }
    let opened = open(&hwp);
    assert_eq!(opened.page_count(), doc.page_count());
    assert!(images(&opened) == images(&doc));
}

#[test]
fn an_image_without_compression_stays_without_it() {
    let source = read(REPORT);
    let doc = open(&source);
    let stored: Vec<_> = entries(&source)
        .into_iter()
        .filter(|(name, _)| name.ends_with(".png") || name.ends_with(".jpg"))
        .filter(|(name, _)| name.starts_with("BinData/"))
        .filter(|(_, (method, ..))| *method == zip::CompressionMethod::Stored)
        .map(|(_, (_, stored, _))| stored)
        .collect();
    assert!(stored.len() > 10);

    let hwpx = doc.export_hwpx_native().unwrap();
    let saved = entries(&hwpx);
    let hwp = doc.export_hwp_with_adapter().unwrap();
    let streams = hwp_streams(&hwp);
    for image in &stored {
        assert!(saved.values().any(|(method, data, _)| {
            *method == zip::CompressionMethod::Stored && data == image
        }));
        assert!(streams.contains(image));
    }
    for saved in [&hwp, &hwpx] {
        let opened = open(saved);
        assert_eq!(opened.page_count(), doc.page_count());
        assert!(images(&opened) == images(&doc));
    }
    // The record in the HWP file says it in the same way as a file of Hancom's program.
    let opened = open(&hwp);
    let without = opened
        .document()
        .doc_info
        .bin_data_list
        .iter()
        .filter(|record| record.compression == BinDataCompression::NoCompress);
    let mut found = 0;
    for record in without {
        assert_eq!(record.data_type, BinDataType::Embedding);
        assert_eq!(record.attr & 0x0030, 0x0020);
        found += 1;
    }
    assert_eq!(found, stored.len());
}

#[test]
fn a_new_image_and_a_bitmap_are_saved_correctly() {
    let mut doc = open(&read(KOREAN_EXAM));
    let content = &mut doc.document_mut().bin_data_content;
    let new = b"a new image".repeat(30);
    content[0].data = BinDataBytes::Loaded(new.clone());
    let hwp = doc.export_hwp_with_adapter().unwrap();
    let hwpx = doc.export_hwpx_native().unwrap();
    for saved in [&hwp, &hwpx] {
        let opened = open(saved);
        assert!(images(&opened) == images(&doc));
        assert!(images(&opened).iter().any(|(_, data)| *data == new));
    }
}

/// An HWP file has no checksum for an image. So a damaged image of an HWPX file must not get there.
#[test]
fn a_damaged_image_does_not_get_into_an_hwp_file() {
    let source = read(KOREAN_EXAM);
    let (name, (_, stored, _)) = entries(&source)
        .into_iter()
        .filter(|(name, (method, ..))| {
            name.starts_with("BinData/") && *method == zip::CompressionMethod::Deflated
        })
        .max_by_key(|(_, (_, stored, _))| stored.len())
        .unwrap();
    let start = source
        .windows(stored.len())
        .position(|found| found == stored)
        .unwrap();
    let mut damaged = source.clone();
    let middle = start + stored.len() / 2;
    damaged[middle..middle + 8].fill(0xA5);
    assert!(entries(&damaged)[&name].2.is_none());

    let hwp = open(&damaged).export_hwp_with_adapter().unwrap();
    let streams = hwp_streams(&hwp);
    assert!(!streams
        .iter()
        .any(|stream| stream.windows(8).any(|found| found == [0xA5; 8])));
    let empty = images(&open(&hwp))
        .into_iter()
        .filter(|(_, data)| data.is_empty())
        .count();
    let empty_before = images(&open(&source))
        .into_iter()
        .filter(|(_, data)| data.is_empty())
        .count();
    assert_eq!(empty, empty_before + 1);
}

/// The size of an OLE object stands before its content in both formats.
#[test]
fn an_ole_object_keeps_its_size_in_an_hwp_file() {
    let doc = open(&read("samples/한셀OLE.hwpx"));
    let hwp = doc.export_hwp_with_adapter().unwrap();
    let mut found = 0;
    for stream in hwp_streams(&hwp) {
        let mut content = Vec::new();
        let read = flate2::read::DeflateDecoder::new(stream.as_slice()).read_to_end(&mut content);
        if read.is_ok() && content.len() > 12 && content[4..8] == [0xD0, 0xCF, 0x11, 0xE0] {
            assert_eq!(content[..4], (content.len() as u32 - 4).to_le_bytes());
            found += 1;
        }
    }
    assert!(found > 0);
}
