//! A field can begin in one paragraph and end in a later one. Hancom's program does not open a HWPX file with the end of
//! a field that is not open. So a copy of the last paragraph must not bring a second end, and a deletion of the first
//! paragraph must not leave one. The test looks at the XML of the file.
#![cfg(not(target_arch = "wasm32"))]
use nothing_lost::{open, proof, Pages};
use rhwp::model::control::Control;
use rhwp::wasm_api::HwpDocument;
use std::io::{Cursor, Read};

#[allow(dead_code)]
mod everything_in {
    include!("../common/everything_in.rs");
}
#[allow(dead_code)]
mod nothing_lost {
    include!("../common/nothing_lost.rs");
}

/// Forms with a field over several paragraphs of the body.
const FORMS: [&str; 5] = [
    "samples/issue2813/dangjik_dutylog.hwpx",
    "samples/issue4599/36374873_night_guard_log.hwpx",
    "samples/issue6194/156494392_agri_press_release.hwpx",
    "samples/issue8735/whitespace_host_approval_table.hwpx",
    "samples/table-vpos-01.hwp",
];

/// How many fields the sections of the file have. Each end closes a field that is open.
fn fields_of_file(name: &str, doc: &HwpDocument) -> usize {
    let bytes = doc.export_hwpx_native().unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let mut open: Vec<String> = Vec::new();
    let mut count = 0;
    for section in 0.. {
        let Ok(mut entry) = archive.by_name(&format!("Contents/section{section}.xml")) else {
            break;
        };
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        for tag in xml.split("<hp:field").skip(1) {
            let attribute = |name: &str| {
                let value = tag.split_once(&format!(" {name}=\"")).unwrap().1;
                value.split('"').next().unwrap().to_string()
            };
            if tag.starts_with("Begin") {
                open.push(attribute("id"));
                count += 1;
            } else if tag.starts_with("End") {
                let id = attribute("beginIDRef");
                let at = open.iter().position(|open| *open == id);
                let at = at.unwrap_or_else(|| panic!("{name}: the end of field {id} has no begin"));
                open.remove(at);
            }
        }
    }
    assert_eq!(open, Vec::<String>::new(), "{name}: fields without an end");
    count
}

/// The first and the last paragraph of a field in the first section.
fn field_over_paragraphs(doc: &HwpDocument) -> (usize, usize) {
    let paragraphs = &doc.document().sections[0].paragraphs;
    let has_end = |id: u32| {
        paragraphs.iter().position(|paragraph| {
            (paragraph.orphan_field_ends.iter()).any(|end| end.begin_id_ref == id)
        })
    };
    let mut begins = paragraphs.iter().enumerate().flat_map(|(at, paragraph)| {
        (paragraph.controls.iter()).filter_map(move |control| match control {
            Control::Field(field) => Some((at, field.field_id)),
            _ => None,
        })
    });
    begins
        .find_map(|(at, id)| Some((at, has_end(id)?)))
        .unwrap()
}

fn length(doc: &HwpDocument, para: usize) -> usize {
    doc.document().sections[0].paragraphs[para]
        .text
        .chars()
        .count()
}

#[test]
fn a_copy_of_the_last_paragraph_has_no_second_end() {
    for name in FORMS {
        let mut doc = open(name);
        let fields = fields_of_file(name, &doc);
        let (_, last) = field_over_paragraphs(&doc);
        let end = length(&doc, last);
        proof(
            "a copy of the end of a field",
            &mut doc,
            Pages::Count,
            |doc| {
                doc.copy_selection_native(0, last, 0, last, end).unwrap();
                doc.paste_internal_native(0, 0, 0).unwrap();
            },
        );
        assert_eq!(fields_of_file(name, &doc), fields, "{name}");
        // The field still ends in its own paragraph.
        let (first, last_now) = field_over_paragraphs(&doc);
        assert!(
            first < last_now && last_now >= last,
            "{name}: {first} {last_now}"
        );
    }
}

#[test]
fn a_cut_and_a_paste_keep_the_end() {
    for name in FORMS {
        let mut doc = open(name);
        let fields = fields_of_file(name, &doc);
        let (_, last) = field_over_paragraphs(&doc);
        let end = length(&doc, last);
        if end == 0 {
            continue;
        }
        doc.copy_selection_native(0, last, 0, last, end).unwrap();
        doc.delete_range_native(0, last, 0, last, end, None)
            .unwrap();
        doc.paste_internal_native(0, last, 0).unwrap();
        assert_eq!(fields_of_file(name, &doc), fields, "{name}");
    }
}

#[test]
fn without_the_first_paragraph_the_field_has_no_end() {
    for name in FORMS {
        let mut doc = open(name);
        let fields = fields_of_file(name, &doc);
        let (first, last) = field_over_paragraphs(&doc);
        assert!(first < last, "{name}");
        doc.delete_paragraph_native(0, first).unwrap();
        assert!(fields_of_file(name, &doc) < fields, "{name}");
    }
}
