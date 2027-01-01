// A proof that a command loses nothing: directly after it, after a save in both formats, after an undo and after a redo.
//
// A document can have all its text while the pages do not show it. So the proof looks at the document and at the pages.
//
// A test includes this file in a module, beside `everything_in.rs`.
use super::everything_in::{changes, everything, no_changes};
use lost_letters::{hidden, more, of_each_page, rest, where_hidden, Things};
use rhwp::wasm_api::HwpDocument;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[allow(dead_code)]
pub mod lost_letters {
    include!("../../measure/lost_letters.rs");
}

/// Made with Hancom's program: 15 tables, one in a cell, pictures, captions with numbers, notes, equations, headings,
/// lists of contents, bookmarks, a header and more than 100 references and links.
pub const RICH: &str = "samples/contents_and_references/hancom-mac-cases-codes.hwpx";
/// Another one, with the same styles and the same names of bookmarks.
pub const OTHER: &str = "samples/contents_and_references/hancom-mac-cases-2.hwpx";
/// A report of 215 pages with 102 tables, 82 pictures and 275 notes.
pub const REPORT: &str = "samples/정책연구용역사업 중간진도보고서(살아있는 간장 기증자의 의학적 선별기준 연구).hwpx";

pub fn open(path: &str) -> HwpDocument {
    HwpDocument::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// A table of two rows and three columns in the rich document.
pub const TABLE: usize = 69;

/// The rich document with a comment, and with a picture, a note, a comment, a table with a caption, a list of
/// references, a heading and an equation in the cells of one table.
pub fn rich() -> HwpDocument {
    let mut doc = open(RICH);
    let comment = |text: &str| json!({"author": "Reviewer", "text": text, "time": "2027-01-01T00:00:00Z"}).to_string();
    doc.insert_memo_json_native(0, 0, 0, 2, &comment("about the title")).unwrap();

    let mut png = std::io::Cursor::new(Vec::new());
    let picture = image::RgbImage::from_fn(8, 6, |x, y| image::Rgb([(x * 30) as u8, (y * 40) as u8, 90]));
    picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let text = |doc: &mut HwpDocument, cell: usize, text: &str| {
        doc.insert_text_in_cell_native(0, TABLE, 0, cell, 0, 0, text).unwrap();
    };
    text(&mut doc, 0, "그림과 각주와 메모");
    let bold = r##"{"bold":true,"textColor":"#ff0000"}"##;
    doc.apply_char_format_in_cell_native(0, TABLE, 0, 0, 0, 0, 2, bold).unwrap();
    doc.insert_memo_by_path_json_native(0, TABLE, &cell_path(0).to_string(), 8, 10, &comment("in a cell")).unwrap();
    doc.insert_footnote_by_path_native(0, TABLE, &[(0, 0, 0)], 5).unwrap();
    let png = png.into_inner();
    doc.insert_picture_in_text_native(0, TABLE, &vec![(0, 0, 0)], 2, &png, (1500, 1200), (8, 6), "png", "small")
        .unwrap();
    for (cell, first, last) in [(1, 43, 43), (2, 39, 39), (3, 60, 62), (4, 76, 76)] {
        let end = doc.document().sections[0].paragraphs[last].text.chars().count();
        doc.copy_selection_native(0, first, 0, last, end).unwrap();
        doc.paste_internal_in_cell_native(0, TABLE, 0, cell, 0, 0).unwrap();
    }
    text(&mut doc, 5, "끝 칸");
    doc
}

fn cell_path(cell: usize) -> Value {
    json!([{"controlIndex": 0, "cellIndex": cell, "cellParaIndex": 0}])
}

/// The text of all pages, and the place in the document of each text that a person sees. So a value in another cell is a
/// difference. The order of the objects on a page can be different in the two formats.
fn lines_of_pages(doc: &HwpDocument) -> Vec<Vec<String>> {
    let pages = (0..doc.page_count()).map(|page| doc.extract_page_text_native(page).unwrap());
    let sorted = pages.zip(of_each_page(doc, true)).map(|(text, page)| {
        let mut lines: Vec<String> = text.lines().map(str::trim).map(String::from).collect();
        lines.retain(|line| !line.is_empty());
        lines.sort();
        lines.extend(page.places());
        lines
    });
    sorted.collect()
}

/// How to compare the pages after a new opening. The text of all pages of a long document takes a minute.
#[derive(Clone, Copy, PartialEq)]
pub enum Pages {
    Text,
    /// The text, if the file has the format that the document came from. The layout of an opened table changes a little at
    /// its first edit, so both documents get a letter in this table (section, paragraph and control).
    AfterAnEdit([usize; 3]),
    Count,
    /// A known fault: a file has another number of pages when it is opened again. If this is repaired, the test fails.
    #[allow(dead_code)]
    OtherCount,
}

/// The commands that still hide letters, numbers or objects, and how many. Most of them put content into narrow cells, and the
/// cells become higher than a page. FORK.md has a row for them. This list can only become shorter.
const HIDE_THINGS: [(&str, i64); 21] = [
    ("nothing", 13),
    ("letters", 13),
    ("HWPX into HWP, nothing", 13),
    ("HWP into HWPX, nothing", 13),
    ("HWP into HWP, nothing", 13),
    ("into a cell, nothing", 530),
    ("into a cell, styles", 534),
    ("a part in a report", 5),
    ("left, HWPX", 132),
    ("left, HWP", 132),
    ("right, HWPX", 474),
    ("right, HWP", 474),
    ("nested, HWPX", 526),
    ("nested, HWP", 526),
    ("notes, left", 18),
    ("notes, right", 18),
    ("pictures, left", 348),
    ("pictures, right", 293),
    ("pictures, nested", 33),
    ("rich: to a table", 8),
    ("report: to a table", 59),
];

/// Each letter, number and object of the document is visible on a page with its look, except those that were hidden before.
fn shows_everything(name: &str, file: &str, doc: &HwpDocument, before: &Things) {
    let now = hidden(doc, true);
    let lost = more(before, &now);
    let known = HIDE_THINGS.iter().find(|(known, _)| *known == name).map_or(0, |(_, count)| *count);
    let places = if lost == known { Vec::new() } else { where_hidden(doc) };
    let lost_things = rest(before, &now);
    assert_eq!(lost, known, "{name}{file}: nobody can see {lost_things:?}, in {places:#?}");
}

/// Does the command, saves the document, undoes the command and repeats it. Gives all lines before and after it.
pub fn proof(name: &str, doc: &mut HwpDocument, pages: Pages, act: impl FnOnce(&mut HwpDocument)) -> [Vec<String>; 2] {
    let own = doc.get_source_format();
    let show = |doc: &HwpDocument, format: &str| match pages {
        Pages::Text => lines_of_pages(doc),
        Pages::AfterAnEdit(_) if format.eq_ignore_ascii_case(&own) => lines_of_pages(doc),
        _ => vec![Vec::new(); doc.page_count() as usize],
    };
    let before = everything(doc.document());
    let hidden_before = hidden(doc, true);
    let file_before = doc.export_hwpx_native().unwrap();
    let undo = doc.save_snapshot_native();
    act(doc);
    let after = everything(doc.document());
    shows_everything(name, "", doc, &hidden_before);
    let file_after = doc.export_hwpx_native().unwrap();
    let hwp_after = doc.export_hwp().unwrap();
    let redo = doc.save_snapshot_native();
    let edit = |doc: &mut HwpDocument| {
        if let Pages::AfterAnEdit([section, para, control]) = pages {
            doc.insert_text_in_cell_native(section, para, control, 0, 0, 0, "x").unwrap();
        }
    };
    edit(doc);
    let mut other_counts = 0;
    for (format, bytes) in [("HWPX", &file_after), ("HWP", &hwp_after)] {
        let mut opened = HwpDocument::from_bytes(bytes).unwrap();
        let changed = changes(&after, &everything(opened.document()));
        // What a save changes also without the command is no fault of the command.
        let known = if changed != no_changes() && format == "HWPX" {
            let opened = HwpDocument::from_bytes(&file_before).unwrap();
            changes(&before, &everything(opened.document()))
        } else {
            no_changes()
        };
        assert_eq!(changed, known, "{name}: a {format} file");
        shows_everything(name, &format!(": a {format} file"), &opened, &hidden_before);
        edit(&mut opened);
        let (pages_now, pages_after) = (show(&opened, format), show(doc, format));
        if pages == Pages::OtherCount {
            other_counts += usize::from(pages_now.len() != pages_after.len());
            continue;
        }
        let pages = pages_now;
        assert_eq!(pages.len(), pages_after.len(), "{name}: the number of pages of a {format} file");
        for (page, (found, wanted)) in pages.iter().zip(&pages_after).enumerate() {
            let rest = changes(wanted, found);
            assert!(found == wanted, "{name}: page {page} of a {format} file: {rest:#}");
        }
    }
    let fault = pages == Pages::OtherCount;
    assert_eq!(other_counts > 0, fault, "{name}: the saved files have the right number of pages now");
    doc.restore_snapshot_native(undo).unwrap();
    assert_eq!(everything(doc.document()), before, "{name}: undo");
    assert!(doc.export_hwpx_native().unwrap() == file_before, "{name}: the file after an undo");
    doc.restore_snapshot_native(redo).unwrap();
    assert_eq!(everything(doc.document()), after, "{name}: redo");
    assert!(doc.export_hwpx_native().unwrap() == file_after, "{name}: the file after a redo");
    [before, after]
}

/// Each thing is visible after the command and in a saved file of each format. Use `proof` if you can. This is for
/// documents whose pages or page numbers are not the same after a new opening. FORK.md has rows for them.
pub fn stays_visible(name: &str, doc: &mut HwpDocument, act: impl FnOnce(&mut HwpDocument)) {
    let before = hidden(doc, true);
    act(doc);
    shows_everything(name, "", doc, &before);
    let files = [("HWPX", doc.export_hwpx_native().unwrap()), ("HWP", doc.export_hwp().unwrap())];
    for (format, bytes) in files {
        let opened = HwpDocument::from_bytes(&bytes).unwrap();
        shows_everything(name, &format!(": a {format} file"), &opened, &before);
    }
}

/// What can be different after a command: the numbers that a reference shows, the name of a second bookmark and the name
/// of a second style. Without `looks`, also the format, because the text can take that of the document.
pub fn plain(lines: impl IntoIterator<Item = String>, looks: bool) -> Vec<String> {
    let plain = |line: String| {
        let mut line = line.trim_start().replace(" (2)", "").replace(" 사본1]", "]");
        if !looks && line.starts_with('P') {
            line.truncate(line.find("\" [").unwrap_or(line.len()) + 1);
        }
        let references = line.matches("{reference}").count();
        if references > 0 {
            line = format!("P with {references} references");
        }
        line
    };
    let mut lines: Vec<String> = lines.into_iter().map(plain).collect();
    lines.retain(|line| !line.starts_with("reference shows"));
    lines
}

/// A reference and its target are in the same part of the document, and each reference shows its target.
///
/// `part`: the paragraphs of the new part in the first section, or the section that they are in.
pub fn references_stay(name: &str, doc: &mut HwpDocument, count: usize, in_part: impl Fn(usize, usize) -> bool) {
    let report = doc.update_cross_references_native().unwrap();
    assert_eq!((report.total, report.changed), (count, 0), "{name}");
    assert_eq!(report.unresolved, [], "{name}");
    let mut found = 0;
    for (section, content) in doc.document().sections.iter().enumerate() {
        for (para, paragraph) in content.paragraphs.iter().enumerate() {
            for control in &paragraph.controls {
                let rhwp::model::control::Control::Field(field) = control else {
                    continue;
                };
                let Some(target) = doc.reference_place_native(&field.command) else {
                    continue;
                };
                let (from, to) = (in_part(section, para), in_part(target.place.section, target.place.para));
                assert_eq!(from, to, "{name}: {} in {section} {para}", field.command);
                found += 1;
            }
        }
    }
    assert!(found > 0, "{name}");
}

/// The numbers of the headings, the objects and the notes, in the order of the document, and the names of the bookmarks.
pub fn numbers(doc: &HwpDocument) -> BTreeMap<String, Vec<String>> {
    let mut numbers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for target in doc.reference_targets_native() {
        numbers.entry(format!("{:?}", target.kind)).or_default().push(target.number);
    }
    numbers
}
