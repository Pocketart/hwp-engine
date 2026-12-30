//! The text of some documents uses a number of a letter format that the document does not define. A person can open
//! and change such a document, so the save as HWPX must not fail. The saved file has no undefined number, and the
//! report says how many places have another format now.

use rhwp::document_core::DocumentCore;
use rhwp::model::control::{CharOverlap, Control};
use rhwp::serializer::{ContentLossCode, ContentLossSubject};
use std::collections::HashSet;
use std::io::Read;

/// Each document, and the number of places in its text with an undefined format.
const SAMPLES: [(&str, u32); 3] = [
    ("mydocs/report/edit_demo_4689/after.hwp", 1),
    ("mydocs/report/edit_demo_4664/after.hwp", 1),
    (
        "tests/fixtures/hwpx_cell_frame_print/pr8031-page-number-cell.hwpx",
        3,
    ),
];

fn open(sample: &str) -> DocumentCore {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(sample);
    DocumentCore::from_bytes(&std::fs::read(path).expect("the sample is there")).expect("it opens")
}

/// The XML parts of an HWPX file.
fn parts(bytes: &[u8]) -> Vec<(String, String)> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("a zip file");
    let names: Vec<String> = zip
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
    names
        .into_iter()
        .filter(|name| name.starts_with("Contents/") && name.ends_with(".xml"))
        .map(|name| {
            let mut text = String::new();
            zip.by_name(&name)
                .unwrap()
                .read_to_string(&mut text)
                .unwrap();
            (name, text)
        })
        .collect()
}

fn numbers<'a>(xml: &'a str, before: &'a str) -> impl Iterator<Item = u32> + 'a {
    xml.split(before).skip(1).map(|rest| {
        rest.split('"')
            .next()
            .and_then(|number| number.parse().ok())
            .expect("a number")
    })
}

/// The numbers of letter formats in a saved file that its header does not define.
fn undefined(bytes: &[u8]) -> Vec<(String, u32)> {
    let parts = parts(bytes);
    let defined: HashSet<u32> = parts
        .iter()
        .filter(|(name, _)| name.ends_with("header.xml"))
        .flat_map(|(_, xml)| numbers(xml, "<hh:charPr id=\"").collect::<Vec<_>>())
        .collect();
    parts
        .iter()
        .flat_map(|(name, xml)| {
            numbers(xml, "charPrIDRef=\"")
                .chain(numbers(xml, " prIDRef=\""))
                .map(|number| (name.clone(), number))
                .collect::<Vec<_>>()
        })
        .filter(|(_, number)| *number != u32::MAX && !defined.contains(number))
        .collect()
}

fn text_of_pages(core: &DocumentCore) -> Vec<String> {
    (0..core.page_count())
        .map(|page| core.extract_page_text_native(page).expect("text of a page"))
        .collect()
}

#[test]
fn each_sample_is_saved_with_a_warning_and_without_an_undefined_number() {
    for (sample, places) in SAMPLES {
        let core = open(sample);
        let saved = core
            .export_hwpx_native_with_report()
            .unwrap_or_else(|error| panic!("{sample}: {error}"));
        assert_eq!(undefined(saved.bytes()), [], "{sample}");

        let losses = saved.content_loss().losses();
        assert_eq!(losses.len(), 1, "{sample}: {losses:?}");
        assert_eq!(losses[0].code, ContentLossCode::UndefinedReferenceReplaced);
        assert_eq!(losses[0].subject, ContentLossSubject::LetterFormat);
        assert_eq!(losses[0].places, Some(places), "{sample}");

        let again = DocumentCore::from_bytes(saved.bytes()).expect("the saved file opens");
        assert_eq!(text_of_pages(&again), text_of_pages(&core), "{sample}");
        // The saved file has no fault, so the next save has no warning.
        let next = again.export_hwpx_native_with_report().unwrap();
        assert!(next.content_loss().is_empty(), "{sample}");
    }
}

/// The text gets the letter format of its paragraph style, not the first one of the document.
#[test]
fn the_text_gets_the_letter_format_of_its_style() {
    let core = open("mydocs/report/edit_demo_4664/after.hwp");
    assert_eq!(core.document().doc_info.styles[0].char_shape_id, 8);
    let saved = core.export_hwpx_native_with_report().unwrap();
    let again = DocumentCore::from_bytes(saved.bytes()).unwrap();
    let table = again.document().sections[0]
        .paragraphs
        .iter()
        .flat_map(|paragraph| &paragraph.controls)
        .find_map(|control| match control {
            Control::Table(table) => Some(table),
            _ => None,
        })
        .expect("the table");
    let first = &table.cells[0].paragraphs[0];
    assert!(first.text.starts_with("사다리완주"));
    assert_eq!(first.char_shapes[0].char_shape_id, 8);
}

/// Lists and letters over each other can have the value for "no format of its own".
#[test]
fn lists_and_overlapping_letters_have_no_undefined_number() {
    let mut core = open("mydocs/report/edit_demo_4664/after.hwp");
    let document = core.document_mut();
    let undefined_number = document.doc_info.char_shapes.len() as u32 + 5;
    document.doc_info.numberings.push(Default::default());
    document.doc_info.numberings.last_mut().unwrap().heads[0].char_shape_id = undefined_number;
    document.doc_info.bullets.push(Default::default());
    document.doc_info.bullets.last_mut().unwrap().char_shape_id = undefined_number;
    document.doc_info.styles[1].char_shape_id = undefined_number as u16;
    let paragraph = &mut document.sections[0].paragraphs[1];
    paragraph.controls.push(Control::CharOverlap(CharOverlap {
        chars: vec!['1', '2'],
        char_shape_ids: vec![1, undefined_number],
        ..Default::default()
    }));
    let saved = rhwp::serializer::hwpx::serialize_hwpx_with_report(document).expect("a save");
    assert_eq!(undefined(saved.bytes()), []);
    let xml: String = parts(saved.bytes())
        .into_iter()
        .map(|(_, xml)| xml)
        .collect();
    assert!(
        xml.contains(r#"<hp:charPr prIDRef="1"/><hp:charPr prIDRef="4294967295"/>"#),
        "the defined number stays"
    );
}

#[test]
fn a_document_without_the_fault_has_no_warning() {
    let core = open("samples/hwpx/form-01.hwpx");
    let saved = core.export_hwpx_native_with_report().unwrap();
    assert!(saved.content_loss().is_empty());
}

/// The command line prints the warning in English. `RHWP_LANG=ko` prints it in Korean.
#[test]
fn the_command_line_prints_the_warning_in_english() {
    let output = std::env::temp_dir().join(format!("rhwp-undefined-{}.hwpx", std::process::id()));
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_rhwp"))
        .args(["export-hwpx", SAMPLES[0].0])
        .arg(&output)
        .arg("--verify-pages")
        .env("RHWP_LANG", "en")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("rhwp runs");
    let _ = std::fs::remove_file(&output);
    let errors = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{errors}");
    let warning = "Warning (save as HWPX): places in the text that use a letter format that the document does not \
                   define: 1. They now have the letter format of their style";
    assert!(errors.lines().any(|line| line == warning), "{errors}");
}
