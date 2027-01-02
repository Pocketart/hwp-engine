//! A letter that keeps the place and the size of all lines of its paragraph needs no new page layout.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::{
    mixed_nested_units_scanned, thread_paragraphs_normalized, thread_styles_resolved,
    thread_tables_measured, WorkCounters,
};
use rhwp::model::control::{Control, FieldType};
use rhwp::model::paragraph::{ColumnBreakType, Paragraph};
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;
use std::mem::{discriminant, Discriminant};

const WASTE: &str = "samples/issue10455/cheonan-waste-plan-full-252p.hwp";
const TAXI: &str = "samples/issue10486/cheongju-taxi-report-173p.hwp";
const GIANT_CELL: &str = "samples/issue1949_giant_cell_nested_tables_perf.hwp";

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// Paragraphs that the page layout places, paragraphs that it copies, tables that it measures and sets of styles.
fn work(edit: impl FnOnce()) -> [u64; 4] {
    let now = || {
        [
            WorkCounters::current().typeset_paragraphs,
            thread_paragraphs_normalized(),
            thread_tables_measured(),
            thread_styles_resolved(),
        ]
    };
    let before = now();
    edit();
    let after = now();
    std::array::from_fn(|index| after[index] - before[index])
}

/// Each box of a page, and each text.
fn boxes(node: &RenderNode, out: &mut Vec<(Discriminant<RenderNodeType>, [f64; 4], String)>) {
    let b = &node.bbox;
    let text = match &node.node_type {
        RenderNodeType::TextRun(run) => run.text.clone(),
        _ => String::new(),
    };
    out.push((
        discriminant(&node.node_type),
        [b.x, b.y, b.width, b.height],
        text,
    ));
    for child in &node.children {
        boxes(child, out);
    }
}

fn assert_pages_of_a_full_layout(doc: &DocumentCore, name: &str) {
    let mut full = DocumentCore::new_empty();
    full.set_document(doc.document().clone());
    assert_eq!(doc.page_count(), full.page_count(), "{name}");
    for page in 0..doc.page_count() {
        let [new, all] = [doc, &full].map(|doc| {
            let mut out = Vec::new();
            boxes(&doc.build_page_render_tree(page).unwrap().root, &mut out);
            out
        });
        assert!(new == all, "{name}: page {}", page + 1);
    }
}

/// A paragraph of plain text with this number of lines, near the middle of the longest section. Its last line has
/// space, and it does not start a page in the saved file.
fn body_place(doc: &DocumentCore, lines: usize) -> (usize, usize) {
    let sections = &doc.document().sections;
    let section = (0..sections.len())
        .max_by_key(|&index| sections[index].paragraphs.len())
        .unwrap();
    let paragraphs = &sections[section].paragraphs;
    let paragraph = (paragraphs.len() / 2..paragraphs.len())
        .find(|&index| {
            let paragraph = &paragraphs[index];
            let length = paragraph.text.chars().count() as u32;
            paragraph.controls.is_empty()
                && paragraph.line_segs.len() == lines
                && paragraph.line_segs[0].vertical_pos != 0
                && length > 12
                && length - paragraph.line_segs[lines - 1].text_start < 20
        })
        .unwrap();
    (section, paragraph)
}

fn letters_in_the_text(path: &str) {
    for lines in [1, 2] {
        let mut doc = open(path);
        let (section, paragraph) = body_place(&doc, lines);
        let end = |doc: &DocumentCore| {
            (doc.document().sections[section].paragraphs[paragraph].text)
                .chars()
                .count()
        };
        // The first edit after a document is opened makes the lines of the paragraph again.
        let at = end(&doc);
        doc.insert_text_native(section, paragraph, at, "가")
            .unwrap();
        let name = format!("{path}: {lines} lines");
        let at = end(&doc);
        let local = work(|| {
            doc.replace_body_text_local_native(section, paragraph, at, 0, "나")
                .unwrap();
            doc.flush_deferred_pagination();
        });
        assert_eq!(local, [0; 4], "{name}: a letter in the editor");
        let letter = work(|| {
            doc.insert_text_native(section, paragraph, at, "다")
                .unwrap();
        });
        assert_eq!(letter, [0; 4], "{name}: a letter");
        let erase = work(|| {
            doc.delete_text_native(section, paragraph, at, 1).unwrap();
        });
        assert_eq!(erase, [0; 4], "{name}: a removed letter");
        assert_pages_of_a_full_layout(&doc, &name);
    }
}

#[test]
fn a_letter_in_the_text_of_a_long_plan_makes_no_page_layout() {
    letters_in_the_text(WASTE);
}

#[test]
fn a_letter_in_the_text_of_a_long_report_makes_no_page_layout() {
    letters_in_the_text(TAXI);
}

/// The paragraph with this property that is the nearest to the middle of the document. Its last line has space.
fn place_near_the_middle(
    doc: &DocumentCore,
    path: &str,
    wanted: impl Fn(&Paragraph) -> bool,
) -> (usize, usize) {
    let places: Vec<_> = (doc.document().sections.iter().enumerate())
        .flat_map(|(s, section)| (0..section.paragraphs.len()).map(move |p| (s, p)))
        .collect();
    let mut order: Vec<_> = (0..places.len()).collect();
    order.sort_by_key(|index| index.abs_diff(places.len() / 2));
    (order.into_iter().map(|index| places[index]))
        .find(|&(s, p)| {
            let paragraph = &doc.document().sections[s].paragraphs[p];
            let length = paragraph.text.chars().count() as u32;
            let last_line = paragraph.line_segs.last().map_or(0, |line| line.text_start);
            paragraph.text.trim().chars().count() > 3
                && length.saturating_sub(last_line) < 25
                && wanted(paragraph)
        })
        .unwrap_or_else(|| panic!("{path} has no such paragraph"))
}

/// The work for a letter, for the same letter in the editor and for a removed letter.
fn letters_after_the_first_edits(doc: &mut DocumentCore, (s, p): (usize, usize)) -> [[u64; 4]; 3] {
    let at = 1
        + (doc.document().sections[s].paragraphs[p].text.chars())
            .position(|letter| !letter.is_whitespace())
            .unwrap();
    // The first edits after a document is opened change the rules for its saved lines.
    for letter in ["가", "나"] {
        doc.insert_text_native(s, p, at, letter).unwrap();
    }
    let letter = work(|| {
        doc.insert_text_native(s, p, at, ".").unwrap();
    });
    let local = work(|| {
        doc.replace_body_text_local_native(s, p, at, 0, ".")
            .unwrap();
        doc.flush_deferred_pagination();
    });
    let erase = work(|| {
        doc.delete_text_native(s, p, at, 1).unwrap();
    });
    [letter, local, erase]
}

fn letters_after_a_page_break(path: &str) {
    let mut doc = open(path);
    let place = place_near_the_middle(&doc, path, |paragraph| {
        paragraph.column_type == ColumnBreakType::Page && paragraph.controls.is_empty()
    });
    assert_eq!(letters_after_the_first_edits(&mut doc, place), [[0; 4]; 3]);
    assert_pages_of_a_full_layout(&doc, path);
}

#[test]
fn a_letter_after_a_page_break_of_a_long_plan_makes_no_page_layout() {
    letters_after_a_page_break(WASTE);
}

#[test]
fn a_letter_after_a_page_break_of_a_long_report_makes_no_page_layout() {
    letters_after_a_page_break(TAXI);
}

#[test]
fn a_letter_after_a_page_break_of_a_regulation_makes_no_page_layout() {
    letters_after_a_page_break("samples/76076_regulatory_analysis.hwp");
}

#[test]
fn a_letter_after_a_column_break_makes_no_page_layout() {
    let path = "samples/exam_kor.hwp";
    let mut doc = open(path);
    let place = place_near_the_middle(&doc, path, |paragraph| {
        paragraph.column_type == ColumnBreakType::Column && paragraph.controls.is_empty()
    });
    assert_eq!(letters_after_the_first_edits(&mut doc, place), [[0; 4]; 3]);
    assert_pages_of_a_full_layout(&doc, path);
}

/// The kinds of controls in a paragraph.
fn kinds(paragraph: &Paragraph) -> Vec<&'static str> {
    (paragraph.controls.iter())
        .map(|control| match control {
            Control::SectionDef(_) => "section",
            Control::ColumnDef(_) => "columns",
            Control::Header(_) => "header",
            Control::Footer(_) => "footer",
            Control::Footnote(_) => "footnote",
            Control::Endnote(_) => "endnote",
            Control::NewNumber(_) => "new number",
            Control::PageNumberPos(_) => "place of the page number",
            Control::PageNumCtrl(_) => "odd or even page",
            Control::PageHide(_) => "hidden page number",
            Control::Bookmark(_) => "bookmark",
            Control::IndexMark(_) => "index mark",
            Control::Field(field) => match field.field_type {
                FieldType::Memo => "memo",
                FieldType::Hyperlink => "link",
                FieldType::ClickHere => "form field",
                _ => "other field",
            },
            Control::Table(_) => "TABLE",
            Control::Shape(_) => "SHAPE",
            Control::Picture(_) => "PICTURE",
            Control::Equation(_) => "EQUATION",
            Control::Ruby(_) => "TEXT ABOVE TEXT",
            Control::CharOverlap(_) => "LETTERS ON EACH OTHER",
            _ => "OTHER",
        })
        .collect()
}

#[test]
fn a_letter_beside_a_note_a_mark_or_a_field_makes_no_page_layout() {
    let two_sections = "samples/semanticist21-20261124-rework/two-sections-2020.hwp";
    let law = "samples/issue8641/labor_standards_report.hwp";
    let speech = "samples/issue8468/156454114-p4g-opening-remarks.hwp";
    let exam = "samples/hwpx/korean-public-institutions/seoul-south-exam-accommodation-2026.hwpx";
    let charter = "samples/issue10242/ulsan_edu_service_charter.hwp";
    let mut slow = Vec::new();
    for (kind, path) in [
        (
            "section",
            "samples/task2093/saved_single_line_spacing_after.hwpx",
        ),
        ("columns", "samples/task2136/neartop_reset_sb2500.hwpx"),
        ("header", two_sections),
        ("footer", two_sections),
        ("footnote", "samples/footnote-01.hwp"),
        ("endnote", "samples/endnote-01.hwp"),
        ("new number", TAXI),
        ("place of the page number", two_sections),
        ("odd or even page", law),
        ("hidden page number", speech),
        ("bookmark", exam),
        ("index mark", "samples/HWP5-nopassword-123456.hwp"),
        ("memo", "samples/basic/english.hwp"),
        ("link", charter),
        ("form field", "samples/issue7793/7793-body.hwpx"),
    ] {
        let mut doc = open(path);
        let place = place_near_the_middle(&doc, path, |paragraph| {
            let kinds = kinds(paragraph);
            kinds.contains(&kind) && kinds.iter().all(|kind| *kind != kind.to_uppercase())
        });
        let work = letters_after_the_first_edits(&mut doc, place);
        if work != [[0; 4]; 3] {
            slow.push(format!("{kind}: {place:?} {work:?}"));
        }
        assert_pages_of_a_full_layout(&doc, kind);
    }
    assert!(slow.is_empty(), "{slow:#?}");
}

/// A paragraph with an object of this kind. All its objects stand in the line.
fn in_the_line(paragraph: &Paragraph, kind: &str) -> bool {
    let kinds = kinds(paragraph);
    kinds.contains(&kind)
        && (paragraph.controls.iter().zip(&kinds)).all(|(control, kind)| {
            *kind != kind.to_uppercase() || control.is_treat_as_char_object()
        })
}

#[test]
fn a_letter_beside_an_object_in_the_line_makes_no_page_layout() {
    let mut slow = Vec::new();
    for (kind, path) in [
        ("EQUATION", "samples/exam_math.hwp"),
        ("EQUATION", "samples/exam_science.hwp"),
        ("EQUATION", "samples/issue10149/paren-control.hwpx"),
        ("PICTURE", "samples/3-10월_교육_통합_2022.hwp"),
        ("PICTURE", "samples/hwpspec.hwp"),
        ("SHAPE", "samples/exam-kor-4p.hwp"),
        ("SHAPE", "samples/issue8167/tac_rectangle_inline.hwpx"),
    ] {
        let mut doc = open(path);
        let place = place_near_the_middle(&doc, path, |paragraph| in_the_line(paragraph, kind));
        let work = letters_after_the_first_edits(&mut doc, place);
        if work != [[0; 4]; 3] {
            slow.push(format!("{kind} {path}: {place:?} {work:?}"));
        }
        assert_pages_of_a_full_layout(&doc, path);
    }
    assert!(slow.is_empty(), "{slow:#?}");
}

#[test]
fn a_letter_beside_an_object_that_is_not_in_the_line_makes_a_page_layout() {
    for (kind, path) in [
        (
            "TABLE",
            "samples/anchor_char_line_height/anchor_char_height.hwpx",
        ),
        ("SHAPE", "samples/복학원서.hwp"),
        ("PICTURE", "samples/issue7484/wrap-repro.hwpx"),
        ("EQUATION", "samples/issue9670/equation-square.hwp"),
        ("TEXT ABOVE TEXT", "samples/dutmal/hancom-mac-dutmal.hwp"),
        (
            "LETTERS ON EACH OTHER",
            "samples/issue1880_anchor_stack_sb_convert.hwpx",
        ),
    ] {
        let mut doc = open(path);
        let place = place_near_the_middle(&doc, path, |paragraph| kinds(paragraph).contains(&kind));
        let work = letters_after_the_first_edits(&mut doc, place);
        assert!(
            work.iter().all(|[typeset, ..]| *typeset > 0),
            "{kind}: {work:?}"
        );
        assert_pages_of_a_full_layout(&doc, kind);
    }
}

#[test]
fn a_memo_that_goes_with_its_text_makes_a_page_layout() {
    let path = "samples/basic/english.hwp";
    let mut doc = open(path);
    let (s, p) = place_near_the_middle(&doc, path, |paragraph| kinds(paragraph) == ["memo"]);
    letters_after_the_first_edits(&mut doc, (s, p));
    let range = &doc.document().sections[s].paragraphs[p].field_ranges[0];
    let (start, end) = (range.start_char_idx, range.end_char_idx);
    let [typeset, ..] = work(|| {
        doc.delete_text_native(s, p, start, end - start).unwrap();
    });
    assert!(doc.document().sections[s].paragraphs[p].controls.is_empty());
    assert!(typeset > 0);
    assert_pages_of_a_full_layout(&doc, path);
}

/// Section, paragraph, control and cell of a cell with short text, near the middle of the document.
fn cell_place(doc: &DocumentCore) -> (usize, usize, usize, usize) {
    let mut places = Vec::new();
    for (s, section) in doc.document().sections.iter().enumerate() {
        for (p, paragraph) in section.paragraphs.iter().enumerate() {
            for (c, control) in paragraph.controls.iter().enumerate() {
                let Control::Table(table) = control else {
                    continue;
                };
                for (i, cell) in table.cells.iter().enumerate() {
                    let text = &cell.paragraphs[0];
                    let length = text.text.chars().count();
                    if text.controls.is_empty()
                        && text.line_segs.len() == 1
                        && (2..6).contains(&length)
                    {
                        places.push((s, p, c, i));
                    }
                }
            }
        }
    }
    places[places.len() / 2]
}

fn letters_in_a_cell(path: &str) {
    let mut doc = open(path);
    let (s, p, c, i) = cell_place(&doc);
    // The first edits after a document is opened change the rules for its saved lines.
    for letter in ["가", "나"] {
        doc.insert_text_in_cell_native(s, p, c, i, 0, 1, letter)
            .unwrap();
    }
    let scanned = mixed_nested_units_scanned();
    let local = work(|| {
        doc.insert_text_in_cell_native_deferred_pagination(s, p, c, i, 0, 1, " ")
            .unwrap();
        doc.flush_deferred_pagination();
    });
    assert_eq!(local, [0; 4], "{path}: a letter in the editor");
    let letter = work(|| {
        doc.insert_text_in_cell_native(s, p, c, i, 0, 1, ".")
            .unwrap();
    });
    assert_eq!(letter, [0; 4], "{path}: a letter");
    let erase = work(|| {
        doc.delete_text_in_cell_native(s, p, c, i, 0, 1, 1).unwrap();
    });
    assert_eq!(erase, [0; 4], "{path}: a removed letter");
    assert_eq!(mixed_nested_units_scanned(), scanned, "{path}");
    assert_pages_of_a_full_layout(&doc, path);
}

#[test]
fn a_letter_in_a_cell_of_a_long_plan_makes_no_page_layout() {
    letters_in_a_cell(WASTE);
}

#[test]
fn a_letter_in_a_cell_of_a_long_report_makes_no_page_layout() {
    letters_in_a_cell(TAXI);
}

#[test]
fn a_letter_in_a_giant_cell_makes_no_page_layout() {
    letters_in_a_cell(GIANT_CELL);
}

#[test]
fn a_letter_that_starts_a_new_line_moves_the_text_after_it() {
    let mut doc = open(TAXI);
    let (section, paragraph) = body_place(&doc, 1);
    let lines = |doc: &DocumentCore| {
        doc.document().sections[section].paragraphs[paragraph]
            .line_segs
            .len()
    };
    let mut placed = 0;
    while lines(&doc) == 1 {
        let [typeset, ..] = work(|| {
            doc.replace_body_text_local_native(section, paragraph, 2, 0, "가")
                .unwrap();
            doc.flush_deferred_pagination();
        });
        placed = typeset;
    }
    assert!(placed > 0);
    assert_pages_of_a_full_layout(&doc, TAXI);
}

#[test]
fn a_letter_beside_an_object_in_the_right_column_gives_three_pages() {
    let path = "samples/issue10166/square_ole_right_lane.hwp";
    let mut doc = open(path);
    assert_eq!(doc.page_count(), 2);
    for letter in ["가", "나"] {
        doc.insert_text_native(0, 32, 2, letter).unwrap();
        assert_eq!(doc.page_count(), 3);
        assert_pages_of_a_full_layout(&doc, path);
    }
}
