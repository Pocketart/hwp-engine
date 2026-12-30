//! An HWP document with tracked changes keeps its changes in HWPX, and the deleted text does not appear again.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::document_core::DocumentCore;
use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::serializer::{ContentLossSubject, SerializedDocument};
use std::io::Read;

const DELETED_SECTIONS: &str = "samples/issue7587/track_change_deleted_sections.hwp";
const DELETED_SECTIONS_WITHOUT_SCRIPTS: &str =
    "samples/issue7587/track_change_deleted_sections_no_scripts.hwp";
const CHANGED_TEXT: &str = "samples/issue5169_viewtext_changetracking.hwp";
/// Hancom's program made this file from `CHANGED_TEXT`.
const CHANGED_TEXT_OF_HANCOM: &str =
    "tests/fixtures/issue5169_tracked_visibility/issue5169_viewtext_changetracking.hwpx";
/// Its changes hide text, and the source is an HWPX file.
const CHANGED_HWPX: &str = "samples/issue9026/press_release_orphan_hidden_end.hwpx";

fn read(sample: &str) -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(sample)).unwrap()
}

fn open(bytes: &[u8]) -> DocumentCore {
    DocumentCore::from_bytes(bytes).unwrap()
}

fn save(core: &DocumentCore) -> SerializedDocument {
    core.export_hwpx_native_with_report().unwrap()
}

fn loses_history(saved: &SerializedDocument) -> bool {
    saved
        .content_loss()
        .losses()
        .iter()
        .any(|loss| loss.subject == ContentLossSubject::ReviewHistory)
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut text = String::new();
    zip.by_name(name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

fn text(core: &DocumentCore) -> String {
    fn add(paragraphs: &[Paragraph], out: &mut String) {
        for para in paragraphs {
            out.push_str(&para.text);
            out.push('\n');
            for control in &para.controls {
                if let Control::Table(table) = control {
                    table.cells.iter().for_each(|c| add(&c.paragraphs, out));
                }
            }
        }
    }
    let mut out = String::new();
    for section in &core.document().sections {
        add(&section.paragraphs, &mut out);
    }
    out
}

/// The changes that a section names, in their order: the element and the number of the change. `paraend` is not here,
/// because the versions of Hancom's program write it differently. The file for the comparison is from an old version.
fn marks(section: &str) -> Vec<(String, String)> {
    let mut marks = Vec::new();
    for tag in section.split('<').skip(1) {
        let name = tag.split([' ', '/', '>']).next().unwrap();
        for attribute in ["TcId", "paraTcId", "charTcId"] {
            if let Some(rest) = tag.split(&format!(" {attribute}=\"")).nth(1) {
                let number = rest.split('"').next().unwrap();
                marks.push((format!("{name} {attribute}"), number.to_string()));
            }
        }
    }
    marks
}

/// The lists of the changes and of the authors. Hancom's program removed a paragraph format that nothing uses, so its
/// numbers are different. Each number of a paragraph format is replaced by the format that it names.
fn lists(header: &str) -> String {
    let start = header
        .find("<hh:trackChanges")
        .expect("the list of changes");
    let end = header.find("</hh:refList>").unwrap();
    let mut pieces = header[start..end].split("parashapeID=\"");
    let mut out = pieces.next().unwrap().to_string();
    for piece in pieces {
        let (number, rest) = piece.split_once('"').unwrap();
        let format = header
            .split(&format!("<hh:paraPr id=\"{number}\""))
            .nth(1)
            .expect("the paragraph format is defined");
        let format = format.split("</hh:paraPr>").next().unwrap();
        for element in [
            "hh:align",
            "hh:heading",
            "hc:",
            "hh:lineSpacing",
            "hh:border",
        ] {
            for tag in format.split(&format!("<{element}")).skip(1) {
                out.push_str(tag.split('>').next().unwrap());
            }
        }
        out.push_str(rest);
    }
    out
}

fn check_deleted_sections(sample: &str) {
    let source = open(&read(sample));
    assert_eq!(source.page_count(), 2);
    let saved = save(&source);
    assert!(!loses_history(&saved));
    let reopened = open(saved.bytes());
    assert_eq!(reopened.page_count(), 2);
    assert_eq!(reopened.document().sections.len(), 3);
    assert_eq!(text(&reopened), text(&source));
    for section in 0..2 {
        let xml = part(saved.bytes(), &format!("Contents/section{section}.xml"));
        assert!(xml.contains("<hp:deleteBegin "), "section {section}");
        assert!(xml.contains(r#"paraend="1""#), "section {section}");
    }

    // The model of an HWPX file has no hidden text. A second save tells this, and the pages stay away.
    let again = save(&reopened);
    assert!(loses_history(&again));
    let reopened = open(again.bytes());
    assert_eq!(reopened.page_count(), 2);
    assert_eq!(text(&reopened), text(&source));
}

#[test]
fn a_deleted_section_has_no_page_after_a_save_as_hwpx() {
    check_deleted_sections(DELETED_SECTIONS);
    check_deleted_sections(DELETED_SECTIONS_WITHOUT_SCRIPTS);
}

/// Hancom 12.30 writes `paraend="1"` for each range that contains the end of its paragraph. Without it, that program
/// shows an empty line for the deleted sections, and the document has 3 pages there.
#[test]
fn each_change_at_the_end_of_a_paragraph_contains_the_end() {
    let saved = save(&open(&read(DELETED_SECTIONS)));
    let ends = [0, 1, 2].map(|section| {
        part(saved.bytes(), &format!("Contents/section{section}.xml"))
            .matches(r#" paraend="1""#)
            .count()
    });
    assert_eq!(ends, [159, 10, 95]);
}

/// The start of each stored line, for each paragraph of a section. A paragraph without lines has an empty list.
fn line_starts(section: &str) -> Vec<Vec<u32>> {
    let (mut all, mut open) = (Vec::new(), Vec::new());
    for tag in section.split('<').skip(1) {
        if tag.starts_with("hp:p ") {
            open.push(all.len());
            all.push(Vec::new());
        } else if tag.starts_with("/hp:p>") {
            open.pop();
        } else if let Some(line) = tag.strip_prefix("hp:lineseg ") {
            // A line without a height only says that the source has no line.
            if !line.contains(r#" vertsize="0" textheight="0""#) {
                let start = line.split('"').nth(1).unwrap().parse().unwrap();
                all[*open.last().unwrap()].push(start);
            }
        }
    }
    all
}

/// The first of the joined paragraphs has the stored lines of all. Without them, Hancom's program writes the text of
/// three lines into one line.
#[test]
fn joined_paragraphs_keep_their_stored_lines() {
    let saved = save(&open(&read(CHANGED_TEXT)));
    let starts = line_starts(&part(saved.bytes(), "Contents/section0.xml"));
    let of_hancom = read(CHANGED_TEXT_OF_HANCOM);
    let of_hancom = line_starts(&part(&of_hancom, "Contents/section0.xml"));
    assert_eq!(starts.len(), of_hancom.len());
    for (index, expected) in of_hancom.iter().enumerate() {
        // Hancom's program left out the line of one paragraph. The HWP has this line.
        if !expected.is_empty() {
            assert_eq!(&starts[index], expected, "paragraph {index}");
        }
    }
    assert_eq!(starts[7], [0, 97, 119]);

    let saved = save(&open(&read(DELETED_SECTIONS)));
    let starts = line_starts(&part(saved.bytes(), "Contents/section0.xml"));
    assert_eq!(starts[172], [0, 61]);
}

/// The reader finds the same pages in the saved file, with the lines of joined paragraphs.
#[test]
fn the_saved_text_has_the_pages_of_the_source() {
    for sample in [
        CHANGED_TEXT,
        DELETED_SECTIONS,
        DELETED_SECTIONS_WITHOUT_SCRIPTS,
    ] {
        let source = open(&read(sample));
        let saved = open(save(&source).bytes());
        assert_eq!(saved.page_count(), source.page_count(), "{sample}");
        assert_eq!(text(&saved), text(&source), "{sample}");
    }
}

#[test]
fn the_saved_changes_are_those_of_hancom() {
    let source = open(&read(CHANGED_TEXT));
    let saved = save(&source);
    assert!(!loses_history(&saved));
    let hancom = read(CHANGED_TEXT_OF_HANCOM);
    assert_eq!(
        lists(&part(saved.bytes(), "Contents/header.xml")),
        lists(&part(&hancom, "Contents/header.xml"))
    );
    let ours = part(saved.bytes(), "Contents/section0.xml");
    let theirs = part(&hancom, "Contents/section0.xml");
    assert_eq!(marks(&ours), marks(&theirs));
    assert_eq!(
        ours.matches(r#" merged="1""#).count(),
        theirs.matches(r#" merged="1""#).count()
    );

    let reopened = open(saved.bytes());
    assert_eq!(text(&reopened), text(&source));
    assert_eq!(reopened.page_count(), source.page_count());
}

#[test]
fn a_save_after_an_edit_tells_that_the_hidden_text_is_not_in_the_file() {
    let mut core = open(&read(CHANGED_TEXT));
    core.insert_text_native(0, 0, 0, "가").unwrap();
    let saved = save(&core);
    assert!(loses_history(&saved));
    let xml = part(saved.bytes(), "Contents/section0.xml");
    assert!(!xml.contains("<hp:deleteBegin "));
    assert_eq!(text(&open(saved.bytes())), text(&core));
}

#[test]
fn a_save_of_an_hwpx_source_tells_that_the_hidden_text_is_not_in_the_file() {
    let core = open(&read(CHANGED_HWPX));
    let saved = save(&core);
    assert!(loses_history(&saved));
    assert_eq!(text(&open(saved.bytes())), text(&core));
}
