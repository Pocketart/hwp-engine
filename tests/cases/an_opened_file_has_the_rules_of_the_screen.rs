//! After an edit in a table or beside an object, the layout uses other rules than for an unedited file. A saved file keeps
//! this in a private part, together with the places of the screen. So a new opening gives the same pages.
#![cfg(not(target_arch = "wasm32"))]

use lost_letters::of_each_page;
use rhwp::model::control::Control;
use rhwp::DocumentCore;
use serde_json::{json, Value};
use std::io::{Cursor, Read, Write};

mod another_program {
    include!("../common/another_program.rs");
}

#[allow(dead_code)]
mod lost_letters {
    include!("../../measure/lost_letters.rs");
}

const REPORT: &str = "samples/issue6718/27469-child-allowance-retroactive-support.hwp";
const HWP_PART: &str = "/RhwpEditedLayout";
const HWPX_PART: &str = "META-INF/rhwp-edited-layout";

fn open(file: &[u8]) -> DocumentCore {
    DocumentCore::from_bytes(file).unwrap()
}

fn sample(name: &str) -> DocumentCore {
    open(&std::fs::read(name).unwrap())
}

/// Adds a column at the left of the first table, as a person does it.
fn with_a_new_column(name: &str) -> DocumentCore {
    let mut doc = sample(name);
    let paragraphs = &doc.document().sections[0].paragraphs;
    let (para, control) = (paragraphs.iter().enumerate())
        .find_map(|(index, para)| {
            let is_table = |control: &Control| matches!(control, Control::Table(_));
            Some((index, para.controls.iter().position(is_table)?))
        })
        .unwrap();
    doc.insert_table_column_native(0, para, control, 0, false)
        .unwrap();
    doc
}

fn assert_same_pages(one: &DocumentCore, two: &DocumentCore) {
    let (one, two) = (of_each_page(one, true), of_each_page(two, true));
    assert_eq!(one.len(), two.len());
    for (page, (one, two)) in one.iter().zip(&two).enumerate() {
        assert!(one.all == two.all, "page {page}");
    }
}

fn has(file: &[u8], part: &[u8]) -> bool {
    file.windows(part.len()).any(|bytes| bytes == part)
}

#[test]
fn a_report_has_the_pages_of_the_screen_in_both_formats() {
    let doc = with_a_new_column(REPORT);
    for file in [
        doc.export_hwp_with_adapter_snapshot().unwrap(),
        doc.export_hwpx_native().unwrap(),
    ] {
        assert_same_pages(&doc, &open(&file));
    }
}

/// A document of HWPX always uses the rules for a saved layout. So an edit after the opening does not end them, and it gives
/// the same pages as without the save.
#[test]
fn an_edit_after_the_opening_gives_the_same_pages_as_before_the_save() {
    for name in [
        REPORT,
        "samples/issue9026/press_release_orphan_hidden_end.hwpx",
        "samples/public/12_2027년_모두의_창업_프로젝트_멘토기관_모집_수정공고.hwpx",
    ] {
        let mut doc = with_a_new_column(name);
        let files = [
            doc.export_hwpx_native().unwrap(),
            doc.export_hwp_with_adapter_snapshot().unwrap(),
        ];
        let edit = |doc: &mut DocumentCore| {
            doc.insert_text_native(0, 0, 0, "가").unwrap();
            doc.split_paragraph_native(0, 0, 1, None).unwrap();
        };
        edit(&mut doc);
        for file in files {
            let mut opened = open(&file);
            edit(&mut opened);
            assert_same_pages(&doc, &opened);
        }
    }
}

/// The check after a save compares the file with the document that it wrote. The opened file has the lines of the screen.
#[test]
fn the_check_after_a_save_finds_no_difference() {
    use rhwp::serializer::hwpx::roundtrip;
    for name in [
        REPORT,
        "samples/issue5162_field_wraps_table.hwpx",
        "samples/issue8060/71352_lpg_regulatory_impact.hwp",
    ] {
        let doc = with_a_new_column(name);
        let hwp = open(&doc.export_hwp_with_adapter_snapshot().unwrap());
        let snapshot = doc.prepare_hwp_export_snapshot();
        let other = roundtrip::diff_exported_hwp_documents(snapshot.document(), hwp.document());
        // `--verify` also leaves these differences between the formats out.
        let other = match name.ends_with(".hwpx") {
            true => roundtrip::strip_hwpx_to_hwp_noise(other),
            false => other,
        };
        assert!(other.is_empty(), "{name}: {other:?}");
        let hwpx = open(&doc.export_hwpx_native().unwrap());
        // A HWPX file has one position of the page number in each paragraph. `--verify` also brings both documents
        // into this form first.
        let expected = doc.hwpx_export_expected_document();
        let expected = roundtrip::hwpx_export_expected_document(&expected);
        let opened = roundtrip::hwpx_export_expected_document(hwpx.document());
        let other = roundtrip::diff_exported_hwpx_documents(&expected, &opened);
        let other = match name.ends_with(".hwpx") {
            true => other,
            false => roundtrip::strip_hwp_to_hwpx_noise(other),
        };
        assert!(other.is_empty(), "{name}: {other:?}");

        // A lost line is a difference.
        let mut damaged = hwp.document().clone();
        let lines = damaged.sections[0].paragraphs.iter_mut();
        lines.for_each(|para| para.line_segs.clear());
        let other = roundtrip::diff_exported_hwp_documents(snapshot.document(), &damaged);
        assert!(!other.is_empty(), "{name}");
    }
}

#[test]
fn the_next_save_has_the_same_pages_too() {
    let doc = with_a_new_column(REPORT);
    let opened = open(&doc.export_hwp_with_adapter_snapshot().unwrap());
    let file = opened.export_hwp_with_adapter_snapshot().unwrap();
    assert_same_pages(&doc, &open(&file));
    let file = opened.export_hwpx_native().unwrap();
    assert_same_pages(&doc, &open(&file));
}

/// The height of a divided table in the file is that of its first part, and a file of HWP 3 says where each page starts. A
/// new opening needs the heights and the page starts of the screen.
#[test]
fn long_reports_have_the_pages_of_the_screen() {
    for name in [
        "samples/정책연구용역사업 중간진도보고서(살아있는 간장 기증자의 의학적 선별기준 연구).hwp",
        "samples/issue8060/71352_lpg_regulatory_impact.hwp",
        "samples/hwp3-sample11.hwp",
        "samples/hwp3-sample16.hwp",
    ] {
        let mut doc = sample(name);
        doc.begin_batch_native().unwrap();
        for _ in 0..14 {
            doc.split_paragraph_native(0, 0, 0, None).unwrap();
        }
        doc.end_batch_native().unwrap();
        assert!(doc.page_count() > 40, "{name}: {}", doc.page_count());
        assert_same_pages(&doc, &open(&doc.export_hwp_native().unwrap()));
    }
}

const SENTENCE: &str = "가나다라마바사아자차카타파하 ABC 1,234,567.89 ";

/// The file gets a definition of the columns before the first letter, so all its lines but the first start later there.
#[test]
fn a_file_with_one_definition_more_has_the_lines_of_the_screen() {
    let mut doc = sample("samples/issue5874/italic-repro.hwpx");
    let text = SENTENCE.repeat(6);
    doc.insert_text_native(0, 0, 0, &text).unwrap();
    assert_same_pages(
        &doc,
        &open(&doc.export_hwp_with_adapter_snapshot().unwrap()),
    );
}

/// A HWPX file has a line without height for each paragraph without lines. Such a line must not come to the pages.
#[test]
fn paragraphs_without_lines_have_none_after_the_opening() {
    let doc = with_a_new_column("samples/issue10142/anyang_consent.hwp");
    assert_same_pages(&doc, &open(&doc.export_hwpx_native().unwrap()));
}

/// A HWPX document does not change its rules after an edit, but this file comes from an edited HWP document.
#[test]
fn a_hwpx_file_of_an_edited_hwp_document_keeps_the_rules() {
    let mut doc = sample("samples/issue3587/c-transport-wasm-rows-from-hwpx.hwp");
    let text = SENTENCE.repeat(3);
    doc.insert_text_in_cell_native(0, 11, 0, 0, 0, 0, &text)
        .unwrap();
    assert_same_pages(&doc, &open(&doc.export_hwpx_native().unwrap()));
}

/// A file of an edited document has the same rule as each other file: without an edit, a save writes the same bytes.
#[test]
fn an_opened_file_without_an_edit_gives_the_same_bytes() {
    let file = with_a_new_column(REPORT).export_hwp_native().unwrap();
    let mut opened = open(&file);
    assert!(opened.export_hwp_native().unwrap() == file);

    let last = opened.document().sections[0].paragraphs.len() - 1;
    let before = opened.save_snapshot_native();
    opened.insert_text_native(0, last, 0, "가").unwrap();
    assert!(opened.export_hwp_native().unwrap() != file);
    opened.restore_snapshot_native(before).unwrap();
    assert!(opened.export_hwp_native().unwrap() == file);
}

/// A letter in the text keeps the rules of an unedited file, but not if an edit in a table came before it.
#[test]
fn a_letter_after_the_opening_keeps_the_other_rules() {
    let mut doc = with_a_new_column(REPORT);
    let mut opened = open(&doc.export_hwp_with_adapter_snapshot().unwrap());
    let last = doc.document().sections[0].paragraphs.len() - 1;
    for doc in [&mut doc, &mut opened] {
        doc.insert_text_native(0, last, 0, "가").unwrap();
    }
    assert_same_pages(&doc, &opened);
}

/// The digest of the section decides if the private part is valid.
#[test]
fn a_section_that_another_program_changed_has_its_own_places() {
    let doc = with_a_new_column(REPORT);
    let file = doc.export_hwp_with_adapter_snapshot().unwrap();
    let mut document = rhwp::parser::parse_document(&file).unwrap();
    let place = |document: &rhwp::model::document::Document| {
        let paragraphs = &document.sections[0].paragraphs;
        paragraphs.last().unwrap().line_segs[0].vertical_pos
    };
    let part = (document.extra_streams.iter())
        .find(|(path, _)| path == HWP_PART)
        .cloned()
        .unwrap();
    // Another program writes the section and keeps the unknown part.
    document.sections[0].raw_provenance = None;
    document.sections[0].raw_stream = None;
    document.sections[0].paragraphs[0].line_segs[0].vertical_pos += 1;
    document.sections[0]
        .paragraphs
        .last_mut()
        .unwrap()
        .line_segs[0]
        .vertical_pos = 1234;
    let file = rhwp::serializer::serialize_document(&document).unwrap();
    assert!(!has(&file, &part.1), "the writer must not keep an old part");
    let opened = rhwp::parser::parse_document(&file).unwrap();
    assert_eq!(place(&opened), 1234);
}

#[test]
fn a_document_without_an_edit_has_no_such_part() {
    let doc = sample(REPORT);
    let wide: Vec<u8> = (HWP_PART[1..].encode_utf16())
        .flat_map(u16::to_le_bytes)
        .collect();
    assert!(!has(
        &doc.export_hwp_with_adapter_snapshot().unwrap(),
        &wide
    ));
    assert!(!has(
        &doc.export_hwpx_native().unwrap(),
        HWPX_PART.as_bytes()
    ));
}

/// The same HWP file with another private part.
fn hwp_with_part(file: &[u8], change: &dyn Fn(Vec<u8>) -> Vec<u8>) -> Vec<u8> {
    let mut package = cfb::CompoundFile::open(Cursor::new(file.to_vec())).unwrap();
    let mut part = Vec::new();
    let mut stream = package.open_stream(HWP_PART).unwrap();
    stream.read_to_end(&mut part).unwrap();
    drop(stream);
    let mut stream = package.create_stream(HWP_PART).unwrap();
    stream.write_all(&change(part)).unwrap();
    drop(stream);
    package.into_inner().into_inner()
}

/// The same HWPX file with another private part.
fn hwpx_with_part(file: &[u8], change: &dyn Fn(Vec<u8>) -> Vec<u8>) -> Vec<u8> {
    let mut package = zip::ZipArchive::new(Cursor::new(file)).unwrap();
    let mut changed = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..package.len() {
        let mut entry = package.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let name = entry.name().unwrap().into_owned();
        if name == HWPX_PART {
            bytes = change(bytes);
        }
        let options = zip::write::SimpleFileOptions::default();
        changed.start_file(name, options).unwrap();
        changed.write_all(&bytes).unwrap();
    }
    changed.finish().unwrap().into_inner()
}

fn with_json(part: Vec<u8>, change: &dyn Fn(&mut Value)) -> Vec<u8> {
    let mut json = serde_json::from_slice(&part).unwrap();
    change(&mut json);
    serde_json::to_vec(&json).unwrap()
}

/// The digest says that this part belongs to the section, but something in it is wrong. Then the file opens as a file
/// of another program does.
#[test]
fn a_damaged_part_has_no_effect() {
    let set = |path: &'static str, value: Value| -> Box<dyn Fn(Vec<u8>) -> Vec<u8>> {
        Box::new(move |part| {
            with_json(part, &|json| {
                *json.pointer_mut(path).unwrap() = value.clone();
            })
        })
    };
    let line = |place: i64| json!([{ "paragraph": 0, "first_letter": 0, "lines": [[0, [place, 1000, 1000, 850, 600, 0, 42520], 0]] }]);
    let damages = [
        ("digest", set("/sections/0/digest/0", json!(0))),
        ("version", set("/version", json!(2))),
        ("paragraphs", set("/sections/0/paragraphs", json!(1))),
        ("no sections", set("/sections", json!("none"))),
        (
            "a number that is too large",
            set(
                "/sections/0/screen/moved",
                json!([{ "first": u64::MAX, "paragraphs": 2, "by": 1 }]),
            ),
        ),
        (
            "a paragraph that is not there",
            set(
                "/sections/0/screen/moved",
                json!([{ "first": 0, "paragraphs": 1_000_000, "by": 1 }]),
            ),
        ),
        (
            "a table that is not there",
            set("/sections/0/screen/edited_tables", json!([1_000_000])),
        ),
        (
            "a place that is no number of the engine",
            set("/sections/0/screen/own", line(1 << 40)),
        ),
        (
            "a place after each end",
            set("/sections/0/screen/own", line(i32::MAX.into())),
        ),
        (
            "half of it",
            Box::new(|mut part: Vec<u8>| {
                part.truncate(part.len() / 2);
                part
            }),
        ),
        ("nothing", Box::new(|_| Vec::new())),
        (
            "more than 4 MiB",
            Box::new(|mut part: Vec<u8>| {
                part.resize(part.len() + 4 * 1024 * 1024, b' ');
                part
            }),
        ),
    ];
    let doc = with_a_new_column(REPORT);
    let hwp = doc.export_hwp_with_adapter_snapshot().unwrap();
    let hwpx = doc.export_hwpx_native().unwrap();
    type Change = fn(&[u8], &dyn Fn(Vec<u8>) -> Vec<u8>) -> Vec<u8>;
    for (file, with_part) in [(hwp, hwp_with_part as Change), (hwpx, hwpx_with_part)] {
        let pages = |file: &[u8]| -> Vec<_> {
            let pages = of_each_page(&open(file), true);
            pages.into_iter().map(|page| page.all).collect()
        };
        let of_screen = pages(&file);
        let of_another_program = pages(&another_program::without_our_part(file.clone()));
        assert!(of_screen != of_another_program, "the part has no effect");
        assert!(pages(&with_part(&file, &|part| part)) == of_screen);
        for (damage, change) in &damages {
            let opened = pages(&with_part(&file, change));
            assert!(opened == of_another_program, "{damage}");
        }
    }
}
