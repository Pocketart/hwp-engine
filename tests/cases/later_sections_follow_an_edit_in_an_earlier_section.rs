//! An edit in one section can change the page numbers, headers, footers and margins of the sections
//! after it. The pages after each edit are compared with a full layout of the same document.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::WorkCounters;
use rhwp::model::page::BindingMethod;
use rhwp::DocumentCore;

const SOCIAL: &str = "samples/hwpx/exam_social.hwpx";

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// The same document after a layout of all sections.
fn full(doc: &DocumentCore) -> DocumentCore {
    let mut out = DocumentCore::new_empty();
    out.set_document(doc.document().clone());
    out
}

/// The key of a picture counts how often the document was replaced. That number is left out.
fn pages(doc: &DocumentCore) -> Vec<String> {
    const KEY: &str = "\"sourceImageKey\":\"bin:";
    (0..doc.page_count())
        .map(|page| {
            let tree = doc.get_page_layer_tree_native(page).unwrap();
            let mut parts = tree.split(KEY);
            let mut out = parts.next().unwrap().to_owned();
            for part in parts {
                out.push_str(KEY);
                out.push_str(part.split_once(':').unwrap().1);
            }
            out
        })
        .collect()
}

fn numbers(doc: &DocumentCore) -> Vec<(u64, u64)> {
    (0..doc.page_count())
        .map(|page| {
            let info: serde_json::Value =
                serde_json::from_str(&doc.get_page_info_native(page).unwrap()).unwrap();
            (
                info["sectionIndex"].as_u64().unwrap(),
                info["pageNumber"].as_u64().unwrap(),
            )
        })
        .collect()
}

fn check(doc: &DocumentCore, label: &str) {
    let full = full(doc);
    assert_eq!(numbers(doc), numbers(&full), "{label}");
    let (now, all) = (pages(doc), pages(&full));
    let other: Vec<usize> = (0..now.len()).filter(|&i| now[i] != all[i]).collect();
    assert!(other.is_empty(), "{label}: other pages {other:?}");
}

fn text_of(doc: &DocumentCore, page: u32) -> String {
    doc.extract_page_text_native(page).unwrap()
}

/// Sections with one paragraph each.
fn made(sections: usize) -> DocumentCore {
    let mut doc = DocumentCore::new_empty();
    doc.create_blank_document_native().unwrap();
    for section in 0..sections {
        doc.insert_text_native(section, 0, 0, "본문 글자").unwrap();
        if section + 1 < sections {
            let end = doc.document().sections[section].paragraphs[0]
                .text
                .chars()
                .count();
            doc.split_section_native(section, 0, end).unwrap();
        }
    }
    assert_eq!(doc.document().sections.len(), sections);
    doc
}

fn section_paragraphs(doc: &DocumentCore, section: usize) -> u64 {
    doc.document().sections[section].paragraphs.len() as u64
}

#[test]
fn a_new_page_and_a_removed_page_move_the_later_numbers() {
    let mut doc = open(SOCIAL);
    let before = numbers(&doc);
    doc.insert_page_break_native(0, 20, 0).unwrap();
    let after = numbers(&doc);
    assert_eq!(after.len(), before.len() + 1);
    assert_eq!(after.last().unwrap().1, before.last().unwrap().1 + 1);
    check(&doc, "page break");
    doc.merge_paragraph_native(0, 21).unwrap();
    check(&doc, "page break removed");
}

#[test]
fn a_new_header_and_footer_show_in_the_later_sections() {
    for is_header in [true, false] {
        let mut doc = made(3);
        doc.create_header_footer_native(0, is_header, 0).unwrap();
        doc.insert_text_in_header_footer_native(0, is_header, 0, 0, 0, "HEAD")
            .unwrap();
        check(&doc, &format!("header {is_header}"));
        let shown = pages(&doc).iter().filter(|p| p.contains("HEAD")).count();
        assert_eq!(shown, 3, "header {is_header}");
    }
}

#[test]
fn odd_and_even_headers_change_places_when_a_page_comes_or_goes() {
    let mut doc = made(4);
    // 1 is for even pages, 2 is for odd pages.
    for (apply, text) in [(2, "ODD"), (1, "EVEN")] {
        for is_header in [true, false] {
            doc.create_header_footer_native(0, is_header, apply)
                .unwrap();
            doc.insert_text_in_header_footer_native(0, is_header, apply, 0, 0, text)
                .unwrap();
        }
    }
    check(&doc, "headers");
    doc.insert_page_break_native(0, 0, 2).unwrap();
    assert_eq!(numbers(&doc).last(), Some(&(3, 5)));
    check(&doc, "a page more");
    doc.merge_paragraph_native(0, 1).unwrap();
    assert_eq!(numbers(&doc).last(), Some(&(3, 4)));
    check(&doc, "a page less");
}

#[test]
fn margins_for_two_sides_change_places_too() {
    let mut model = made(3).document().clone();
    for section in &mut model.sections {
        let page = &mut section.section_def.page_def;
        page.binding = BindingMethod::DuplexSided;
        page.margin_gutter = 3000;
        page.margin_left = 8000;
        page.margin_right = 2000;
    }
    let mut doc = DocumentCore::new_empty();
    doc.set_document(model);
    for step in 0..3 {
        doc.insert_page_break_native(0, 0, 1).unwrap();
        check(&doc, &format!("break {step}"));
    }
}

#[test]
fn page_number_fields_in_later_sections_follow() {
    let mut doc = made(3);
    let list_para =
        doc.document().sections[0].paragraphs.len() + doc.document().sections[1].paragraphs.len();
    let done = doc
        .insert_auto_number_at_cursor(0, list_para, 0, "page")
        .unwrap();
    assert!(done.contains("true"), "{done}");
    let before = text_of(&doc, 2);
    doc.insert_page_break_native(0, 0, 2).unwrap();
    let after = text_of(&doc, 3);
    assert_ne!(before, after);
    assert!(after.contains('4'), "{after}");
    check(&doc, "field");
}

#[test]
fn a_section_with_its_own_start_number_stops_the_change() {
    let mut doc = made(4);
    doc.set_section_def_native(2, r#"{"pageNum":10}"#).unwrap();
    assert_eq!(numbers(&doc), [(0, 1), (1, 2), (2, 10), (3, 11)]);
    doc.insert_page_break_native(0, 0, 2).unwrap();
    assert_eq!(numbers(&doc), [(0, 1), (0, 2), (1, 3), (2, 10), (3, 11)]);
    check(&doc, "start number");
}

/// The counter has the body paragraphs that a layout divides into pages.
#[test]
fn no_edit_divides_the_later_sections_into_pages_again() {
    let mut doc = open(SOCIAL);
    let before = WorkCounters::current();
    doc.insert_text_native(0, 20, 0, "가").unwrap();
    let work = WorkCounters::current().since(before).typeset_paragraphs;
    assert!(work <= section_paragraphs(&doc, 0), "letter: {work}");
    let later = numbers(&doc);

    let before = WorkCounters::current();
    doc.insert_page_break_native(0, 20, 0).unwrap();
    let work = WorkCounters::current().since(before).typeset_paragraphs;
    assert_ne!(numbers(&doc), later);
    assert!(work <= section_paragraphs(&doc, 0), "page break: {work}");
}
