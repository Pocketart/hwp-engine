//! A typed letter moves only the lines that it must move, before a save and after it.
//!
//! The first line of this sample has the saved position 20802, which is 277.4 pixels. The page starts at this line.
//! Paragraphs 2 and 5 own a table above their text. Paragraph 7 has a table in its text.
//!
//! Hancom's program made two PDF files of the sample: `tests/fixtures/pr7491_edited_indent/6190-original-2020.pdf`, and
//! `6190-edited-2020.pdf` with a letter before the table of paragraph 7. "발표논문" is at 601.4 pixels in both, and the
//! letter is at 629.0.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;

const SAMPLE: &str = "samples/issue6190/center_align_first_line_indent.hwp";

fn opened() -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(SAMPLE).unwrap()).unwrap()
}

fn saved_as_hwp(doc: &DocumentCore) -> DocumentCore {
    DocumentCore::from_bytes(&doc.export_hwp_native().unwrap()).unwrap()
}

fn saved_as_hwpx(doc: &DocumentCore) -> DocumentCore {
    DocumentCore::from_bytes(&doc.export_hwpx_native().unwrap()).unwrap()
}

/// All that is visible in the body: the tables and the text, with their paragraph and their top in pixels.
#[derive(Debug, Clone, PartialEq)]
struct Seen {
    para: usize,
    what: String,
    top: f64,
    bottom: f64,
}

fn collect(node: &RenderNode, out: &mut Vec<Seen>) {
    let (para, what) = match &node.node_type {
        RenderNodeType::Table(table) => (table.para_index, "table".to_string()),
        RenderNodeType::TextRun(run) if !run.text.trim().is_empty() => {
            (run.para_index, run.text.clone())
        }
        _ => {
            node.children.iter().for_each(|child| collect(child, out));
            return;
        }
    };
    out.push(Seen {
        para: para.unwrap(),
        what,
        top: node.bbox.y,
        bottom: node.bbox.y + node.bbox.height,
    });
}

fn seen(doc: &DocumentCore) -> Vec<Seen> {
    assert_eq!(doc.page_count(), 1);
    let mut out = Vec::new();
    collect(&doc.build_page_render_tree(0).unwrap().root, &mut out);
    out.sort_by(|a, b| (a.para, a.top).partial_cmp(&(b.para, b.top)).unwrap());
    out
}

fn top(page: &[Seen], para: usize, what: &str) -> f64 {
    page.iter()
        .find(|seen| seen.para == para && seen.what.starts_with(what))
        .unwrap_or_else(|| panic!("{what} of paragraph {para} in {page:?}"))
        .top
}

fn assert_near(top: f64, expected: f64, what: &str) {
    assert!(
        (top - expected).abs() < 0.6,
        "{what} is at {top:.1}, not at {expected:.1}"
    );
}

fn assert_same(one: &[Seen], other: &[Seen], what: &str) {
    assert_eq!(one.len(), other.len(), "{what}: {one:?} and {other:?}");
    for (one, other) in one.iter().zip(other) {
        assert_eq!((one.para, &one.what), (other.para, &other.what), "{what}");
        assert_near(one.top, other.top, &format!("{what}: {}", one.what));
    }
}

/// No table and no text covers the one before it.
fn assert_in_order(page: &[Seen], what: &str) {
    for pair in page.windows(2) {
        assert!(
            pair[0].bottom <= pair[1].top + 0.6 || pair[0].top == pair[1].top,
            "{what}: {:?} covers {:?}",
            pair[0],
            pair[1]
        );
    }
}

#[test]
fn a_page_starts_at_its_first_line_as_in_hancoms_program() {
    let doc = opened();
    let page = seen(&doc);
    assert_near(top(&page, 4, "경"), 282.7, "the text of paragraph 4");
    assert_near(top(&page, 5, "table"), 312.2, "the table of paragraph 5");
    assert_near(top(&page, 6, "발"), 601.4, "the text of paragraph 6");

    let mut doc = doc;
    doc.insert_text_native(0, 7, 0, "가").unwrap();
    let typed = seen(&doc);
    assert_near(top(&typed, 6, "발"), 601.4, "paragraph 6 after a letter");
    assert_near(top(&typed, 7, "가"), 629.0, "the letter");
    assert_same(&typed, &seen(&saved_as_hwp(&doc)), "saved as HWP");
    assert_same(&typed, &seen(&saved_as_hwpx(&doc)), "saved as HWPX");

    doc.delete_text_native(0, 7, 0, 1).unwrap();
    assert_same(&seen(&doc), &page, "undo");
}

/// The new table has no saved height. So the saved positions after it are too small for the next table.
#[test]
fn a_table_does_not_cover_the_text_before_it() {
    for para in [1, 3, 4] {
        let mut doc = opened();
        doc.create_table_native(0, para, 0, 2, 2).unwrap();
        for (what, doc) in [("HWP", saved_as_hwp(&doc)), ("HWPX", saved_as_hwpx(&doc))] {
            let what = format!("a table in paragraph {para}, saved as {what}");
            assert_in_order(&seen(&doc), &what);
        }
    }
}

/// The saved position of the first line is not a space above it. With this space, the first two paragraphs are below
/// paragraph 4.
#[test]
fn a_letter_in_the_first_paragraph_keeps_the_order() {
    let mut doc = opened();
    let page = seen(&doc);
    doc.insert_text_native(0, 0, 0, "가").unwrap();
    let typed = seen(&doc);
    assert_near(top(&typed, 0, "가"), 132.3, "the letter");
    assert_same(&typed[1..], &page, "a letter in paragraph 0");
    assert_in_order(&typed, "a letter in paragraph 0");
    assert_same(&typed, &seen(&saved_as_hwp(&doc)), "saved as HWP");
    assert_same(&typed, &seen(&saved_as_hwpx(&doc)), "saved as HWPX");
}

/// Paragraph 2 has its line at the top of its table, and paragraph 5 has it below its table. A letter is below the
/// table in both.
#[test]
fn a_letter_beside_a_table_keeps_the_height_of_the_table() {
    let page = seen(&opened());
    for para in 0..8 {
        let mut doc = opened();
        doc.insert_text_native(0, para, 0, "가").unwrap();
        let typed = seen(&doc);
        let what = format!("a letter in paragraph {para}");
        assert_in_order(&typed, &what);
        assert_same(&seen(&saved_as_hwp(&doc)), &typed, &format!("{what}, HWP"));
        assert_same(
            &seen(&saved_as_hwpx(&doc)),
            &typed,
            &format!("{what}, HWPX"),
        );

        // A second letter moves nothing.
        doc.insert_text_native(0, para, 1, "나").unwrap();
        let more = seen(&doc);
        for (one, two) in typed.iter().zip(&more) {
            assert_near(two.top, one.top, &format!("{what}, and a second one"));
        }
        assert_same(&seen(&saved_as_hwp(&doc)), &more, &format!("{what}, twice"));

        doc.delete_text_native(0, para, 0, 2).unwrap();
        assert_same(&seen(&doc), &page, &format!("undo of {what}"));
        let what = format!("undo of {what}, saved");
        assert_same(&seen(&saved_as_hwp(&doc)), &page, &what);
    }
}

/// The saved positions after an edit are those that the file had, or lower by one line.
#[test]
fn undo_gives_the_saved_positions_back() {
    let positions = |doc: &DocumentCore| -> Vec<i32> {
        (doc.document().sections[0].paragraphs.iter())
            .map(|para| para.line_segs[0].vertical_pos)
            .collect()
    };
    let before = positions(&opened());
    for para in [2, 5] {
        let mut doc = opened();
        doc.insert_text_native(0, para, 0, "가").unwrap();
        assert!(positions(&doc)
            .iter()
            .zip(&before)
            .all(|(now, old)| now >= old));
        doc.delete_text_native(0, para, 0, 1).unwrap();
        assert_eq!(positions(&doc), before, "paragraph {para}");
    }
}

/// Hancom's program opened this document, got one letter at the start, and saved it. The first paragraph had no text,
/// and its line was at the top of its table.
#[test]
fn a_letter_beside_a_table_has_the_saved_positions_of_hancoms_program() {
    let name = "issue5699/37787_regulatory_impact.hwp";
    let positions = |doc: &DocumentCore| -> Vec<i32> {
        (doc.document().sections[0].paragraphs[..12].iter())
            .map(|para| para.line_segs[0].vertical_pos)
            .collect()
    };
    let file = format!("tests/fixtures/hancom_mac/{name}.typed.hwp");
    let hancom = DocumentCore::from_bytes(&std::fs::read(file).unwrap()).unwrap();
    let sample = std::fs::read(format!("samples/{name}")).unwrap();
    let mut doc = DocumentCore::from_bytes(&sample).unwrap();
    doc.insert_text_native(0, 0, 0, "X").unwrap();
    assert_eq!(positions(&doc), positions(&hancom));
}

/// The table of this paragraph is 18.6 pixels below its first line, so the text stays above the table.
#[test]
fn a_line_above_its_table_stays_there() {
    let path = "samples/issue5798/offcolumn_float_table_no_band.hwp";
    let mut doc = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    let page = seen(&doc);
    let line = |page: &[Seen]| page.iter().find(|seen| seen.para == 4).unwrap().top;
    doc.insert_text_native(0, 4, 0, "가").unwrap();
    let typed = seen(&doc);
    assert_near(line(&typed), line(&page), "the first line of paragraph 4");
    assert_near(
        line(&seen(&saved_as_hwp(&doc))),
        line(&page),
        "after a save",
    );
    doc.delete_text_native(0, 4, 0, 1).unwrap();
    assert_same(&seen(&doc), &page, "undo");
}

/// `mydocs/pr/assets/pr_6191/hancom/issue_6134_hancom_2020.pdf` has the first line at 94 pixels, at the top of the page.
/// Its saved position is 631 pixels.
#[test]
fn the_first_line_with_a_large_saved_position_is_at_the_top_of_the_page() {
    let path = "samples/issue6134/156731730_contact_table_logo_overlay.hwpx";
    let doc = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    let seen = seen(&doc);
    let line = seen.iter().find(|seen| seen.para == 0).unwrap();
    assert!((line.top - 94.0).abs() < 3.0, "{line:?}");
}
