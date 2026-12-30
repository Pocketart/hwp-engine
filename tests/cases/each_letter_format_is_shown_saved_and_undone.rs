//! Bold, italic, underline, highlight, size, font and the other formats of letters: in body text, in a cell and in a
//! table in a cell. Each one changes only its letters, gives the pages of a full layout, stays in the saved HWP and
//! HWPX file, and an undo takes it back.
#![cfg(not(target_arch = "wasm32"))]

use random_edits::{full, FORMATS};
use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::DocumentCore;

#[path = "../../measure/random_edits.rs"]
#[allow(dead_code)]
mod random_edits;

/// Section, paragraph and the way into the cells.
type Place = (usize, usize, Vec<(usize, usize, usize)>);

/// Letters 1 to 4 get the format.
const RANGE: std::ops::Range<usize> = 1..4;

fn open(bytes: &[u8]) -> DocumentCore {
    DocumentCore::from_bytes(bytes).unwrap()
}

fn is_long(paragraph: &Paragraph) -> bool {
    paragraph.controls.is_empty()
        && paragraph.text.chars().count() > RANGE.end + 1
        && paragraph
            .text
            .chars()
            .take(RANGE.end + 2)
            .all(|c| !c.is_whitespace())
}

fn find_in(paragraphs: &[Paragraph], depth: usize) -> Option<Vec<(usize, usize, usize)>> {
    for (p, paragraph) in paragraphs.iter().enumerate() {
        if depth == 0 && is_long(paragraph) {
            return Some(vec![(usize::MAX, usize::MAX, p)]);
        }
        for (c, control) in paragraph.controls.iter().enumerate() {
            let Control::Table(table) = control else {
                continue;
            };
            for (i, cell) in table.cells.iter().enumerate() {
                if depth == 0 {
                    continue;
                }
                if let Some(mut path) = find_in(&cell.paragraphs, depth - 1) {
                    // The deepest entry knows only its paragraph until here.
                    path[0].0 = c;
                    path[0].1 = i;
                    path.insert(0, (usize::MAX, usize::MAX, p));
                    return Some(path);
                }
            }
        }
    }
    None
}

/// The first paragraph with enough letters at this depth. 0 is body text.
fn find(doc: &DocumentCore, depth: usize) -> Place {
    let sections = &doc.document().sections;
    let found = sections.iter().enumerate().find_map(|(s, section)| {
        let mut path = find_in(&section.paragraphs, depth)?;
        let paragraph = path.remove(0).2;
        Some((s, paragraph, path))
    });
    found.unwrap()
}

fn properties(doc: &mut DocumentCore, place: &Place, letter: usize) -> serde_json::Value {
    let (s, p, path) = place;
    let json = if path.is_empty() {
        doc.get_char_properties_at_native(*s, *p, letter).unwrap()
    } else {
        doc.get_cell_char_properties_at_by_path(*s, *p, path, letter)
            .unwrap()
    };
    serde_json::from_str(&json).unwrap()
}

fn format(doc: &mut DocumentCore, place: &Place, json: &str) {
    let (s, p, path) = place;
    let (start, end) = (RANGE.start, RANGE.end);
    if path.is_empty() {
        doc.apply_char_format_native(*s, *p, start, end, json)
    } else {
        doc.apply_char_format_in_cell_by_path(*s, *p, path, start, end, json)
    }
    .unwrap();
}

fn pictures(doc: &DocumentCore) -> Vec<String> {
    (0..doc.page_count())
        .map(|page| doc.render_page_svg_native(page).unwrap())
        .collect()
}

/// The properties that a format sets, with the names that a query uses.
fn has(properties: &serde_json::Value, name: &str) -> bool {
    let is = |key: &str, value: serde_json::Value| properties[key] == value;
    match name {
        "bold" | "italic" | "underline" | "strikethrough" | "superscript" => is(name, true.into()),
        "highlight" => is("shadeColor", "#ffff00".into()),
        "color" => is("textColor", "#c00000".into()),
        "larger" => is("fontSize", 2000.into()),
        "smaller" => is("fontSize", 700.into()),
        "new font" => is("fontFamily", "함초롬돋움".into()),
        "narrow" => is("ratios", vec![80; 7].into()),
        "spaced" => is("spacings", vec![20; 7].into()),
        _ => true,
    }
}

fn check(path: &str, depth: usize) {
    let bytes = std::fs::read(path).unwrap();
    let mut doc = open(&bytes);
    let place = find(&doc, depth);
    let start = pictures(&doc);
    let [before, after] = [RANGE.start - 1, RANGE.end].map(|at| properties(&mut doc, &place, at));
    for (name, json) in FORMATS {
        let what = format!("{path}, {name}, {place:?}");
        let saved = doc.save_snapshot_native();
        let was_there = has(&properties(&mut doc, &place, RANGE.start), name);
        format(&mut doc, &place, json);
        for letter in RANGE {
            let now = properties(&mut doc, &place, letter);
            assert!(has(&now, name), "{what}: {now}");
        }
        assert_eq!(
            properties(&mut doc, &place, RANGE.start - 1),
            before,
            "{what}"
        );
        assert_eq!(properties(&mut doc, &place, RANGE.end), after, "{what}");

        let now = pictures(&doc);
        assert!(
            now == pictures(&full(&doc)),
            "{what}: other pages than a full layout"
        );
        assert!(was_there || now != start, "{what}: nobody sees it");

        for (kind, file) in [
            ("HWP", doc.export_hwp_with_adapter().unwrap()),
            ("HWPX", doc.export_hwpx_native().unwrap()),
        ] {
            let mut file = open(&file);
            assert_eq!(file.page_count(), doc.page_count(), "{what}: {kind}");
            let kept = properties(&mut file, &place, RANGE.start);
            assert!(has(&kept, name), "{what}: not in the {kind} file: {kept}");
            let next = properties(&mut file, &place, RANGE.end);
            assert!(
                was_there || name == "plain" || name == "known font" || !has(&next, name),
                "{what}: {kind}"
            );
        }

        doc.restore_snapshot_native(saved).unwrap();
        assert!(
            pictures(&doc) == start,
            "{what}: an undo leaves other pages"
        );
    }
}

const TEXT: &str = "samples/issue1842_cell_tac_group_lineheight.hwp";
const FORM: &str = "samples/issue6442/access_pass_form.hwp";
const HWPX: &str = "samples/issue8925/36415413-page-break-tac-full-gap.hwpx";

#[test]
fn in_body_text() {
    check(TEXT, 0);
    check(HWPX, 0);
}

#[test]
fn in_a_cell() {
    check(FORM, 1);
    check(HWPX, 1);
}

#[test]
fn in_a_table_in_a_cell() {
    check(FORM, 2);
    check(HWPX, 2);
}
