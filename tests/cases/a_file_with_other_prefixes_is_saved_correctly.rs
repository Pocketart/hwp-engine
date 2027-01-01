//! Python writes a HWPX file with the prefixes `ns0`, `ns1` and so on. This is correct XML. A save keeps some parts of
//! this text as they are, so they must get the prefixes that the saved file declares. If not, the saved file is no
//! correct XML, and Hancom's program does not open it.
#![cfg(not(target_arch = "wasm32"))]
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;
use quick_xml::NsReader;
use rhwp::wasm_api::HwpDocument;
use std::collections::BTreeMap;
use std::io::{Cursor, Read};

const FILES: [&str; 6] = [
    "samples/issue7482/long-boundary-8.hwpx",
    "samples/issue8160/tab-leader-independent.hwpx",
    "samples/issue8160/synthetic-italic-independent.hwpx",
    "samples/stored-nested-content-flow/body-0.hwpx",
    "samples/stored-nested-content-flow/cell-top-intact.hwpx",
    "samples/stored-nested-content-flow/overlay-center.hwpx",
];

/// How many elements of the header and the sections have each name. The name of each one has its namespace.
fn elements(name: &str, bytes: &[u8]) -> BTreeMap<String, usize> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut elements = BTreeMap::new();
    for part in ["header", "section0"] {
        let mut xml = String::new();
        let mut entry = archive.by_name(&format!("Contents/{part}.xml")).unwrap();
        entry.read_to_string(&mut xml).unwrap();
        let mut reader = NsReader::from_str(&xml);
        loop {
            let (space, event) = reader.read_resolved_event().unwrap();
            let (Event::Start(tag) | Event::Empty(tag)) = &event else {
                if matches!(event, Event::Eof) {
                    break;
                }
                continue;
            };
            let ResolveResult::Bound(space) = space else {
                panic!("{name}: {part}: {tag:?} has a prefix without a declaration");
            };
            let element = format!("{part} {} {}", space.as_ref(), tag.local_name().as_ref());
            *elements.entry(element).or_default() += 1;
        }
    }
    elements
}

#[test]
fn a_saved_file_declares_all_its_prefixes() {
    for name in FILES {
        let bytes = std::fs::read(name).unwrap();
        let before = elements(name, &bytes);
        let mut doc = HwpDocument::from_bytes(&bytes).unwrap();
        for edit in [false, true] {
            if edit {
                doc.insert_text_native(0, 0, 0, "x").unwrap();
            }
            let after = elements(name, &doc.export_hwpx_native().unwrap());
            for element in [
                "head paraHead",
                "head numbering",
                "paragraph p",
                "paragraph tbl",
            ] {
                let count = |elements: &BTreeMap<String, usize>| -> usize {
                    let found = elements.iter().filter(|(name, _)| name.ends_with(element));
                    found.map(|(_, count)| count).sum()
                };
                assert_eq!(
                    count(&after),
                    count(&before),
                    "{name}: {element}, edit: {edit}"
                );
            }
        }
    }
}
