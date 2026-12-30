//! A color moves no letter, thus the pages of the document stay and only their paint is new.
//! The test counts the paragraphs that a page layout places. The oracle for the pages is the same
//! edit in a batch, which always ends with a page layout, and a full rebuild of the document.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::WorkCounters;
use rhwp::model::control::Control;
use rhwp::model::header_footer::HeaderFooterApply;
use rhwp::model::style::HeadType;
use rhwp::renderer::font_environment::FontEnvironment;
use rhwp::wasm_api::HwpDocument;

const FILES: [&str; 3] = [
    "samples/el-school-001.hwp",
    "samples/hwp-multi-001.hwp",
    "samples/k-water-rfp-2024.hwp",
];
const NUMBERED: [&str; 2] = ["samples/biz_plan.hwp", "samples/hwp-multi-002.hwp"];
const WITH_HEADER: [&str; 2] = [
    "samples/143E433F503322BD33.hwp",
    "samples/pic-in-head-02.hwp",
];
const RED: &str = r##"{"textColor":"#ff0000"}"##;
const PAINT: [&str; 4] = [
    RED,
    r##"{"underline":true,"underlineColor":"#00aa00"}"##,
    r##"{"shadeColor":"#88ff88"}"##,
    r#"{"strikethrough":true}"#,
];

/// The editor sets the fonts after it opens a file. The styles are then resolved with them.
fn open(file: &str) -> HwpDocument {
    let path = format!("{}/{file}", env!("CARGO_MANIFEST_DIR"));
    let mut doc = HwpDocument::from_bytes(&std::fs::read(path).unwrap()).unwrap();
    rebuild(&mut doc);
    doc
}

/// The pages without the count of full restores, which is in the keys of the pictures.
fn pages(doc: &HwpDocument) -> Vec<String> {
    let page = |page| {
        let tree = doc.get_page_layer_tree_native(page).unwrap();
        let mut parts = tree.split("bin:");
        let mut text = parts.next().unwrap().to_string();
        for part in parts {
            text.push_str("bin:");
            text.push_str(part.trim_start_matches(|c: char| c.is_ascii_digit()));
        }
        text
    };
    (0..doc.page_count()).map(page).collect()
}

/// Makes the styles, lines, measurements and pages of the full document again.
fn rebuild(doc: &mut HwpDocument) {
    let fonts = FontEnvironment::from_json(r#"{"id":"other","substitutions":{}}"#).unwrap();
    assert!(doc.set_font_environment(Some(fonts)).unwrap());
    assert!(doc.set_font_environment(None).unwrap());
}

/// The number of paragraphs that a page layout places during `edit`.
fn placed(doc: &mut HwpDocument, edit: impl FnOnce(&mut HwpDocument)) -> u64 {
    let before = WorkCounters::current();
    edit(doc);
    WorkCounters::current().since(before).typeset_paragraphs
}

/// The same edit with a page layout at its end.
fn in_batch(doc: &mut HwpDocument, edit: impl FnOnce(&mut HwpDocument)) {
    doc.begin_batch_native().unwrap();
    edit(doc);
    doc.end_batch_native().unwrap();
}

fn assert_same(painted: &HwpDocument, laid_out: &HwpDocument, case: &str) {
    assert!(pages(painted) == pages(laid_out), "{case}: pages");
    let saved = |doc: &HwpDocument| {
        (
            doc.export_hwp_native().unwrap(),
            doc.export_hwpx_native().unwrap(),
        )
    };
    assert!(saved(painted) == saved(laid_out), "{case}: saved file");
}

fn length(doc: &HwpDocument, section: usize, para: usize) -> usize {
    let text = &doc.document().sections[section].paragraphs[para].text;
    text.chars().count()
}

/// Body paragraphs of text only with the lines of the file, with a number or without one.
fn text_paragraphs(doc: &HwpDocument, numbered: bool) -> Vec<(usize, usize)> {
    let mut places = Vec::new();
    for (s, section) in doc.document().sections.iter().enumerate() {
        for (p, para) in section.paragraphs.iter().enumerate() {
            let shape = &doc.document().doc_info.para_shapes[usize::from(para.para_shape_id)];
            // The engine sets this bit in the lines that it makes.
            let saved = para.line_segs.iter().any(|line| line.tag >> 31 == 0);
            if para.text.chars().count() >= 8
                && saved
                && para.controls.is_empty()
                && (shape.head_type != HeadType::None) == numbered
            {
                places.push((s, p));
            }
        }
    }
    places
}

#[test]
fn colors_of_body_text_keep_the_page_layout() {
    std::thread::scope(|scope| {
        for file in FILES {
            scope.spawn(move || {
                let (mut painted, mut laid_out) = (open(file), open(file));
                let places = text_paragraphs(&painted, false);
                let (s, p) = places[places.len() / 2];
                let original = pages(&painted);
                let end = length(&painted, s, p);
                for format in PAINT {
                    let edit = |doc: &mut HwpDocument| {
                        doc.apply_char_format_native(s, p, 0, end, format).unwrap();
                    };
                    assert_eq!(placed(&mut painted, edit), 0, "{file} {format}");
                    in_batch(&mut laid_out, edit);
                    assert_same(&painted, &laid_out, &format!("{file} {format}"));
                }
                let new = pages(&painted);
                let page = new.iter().zip(&original).position(|(new, old)| new != old);
                let page = page.expect("the paint is not on a page") as u32;
                let pdf = |doc: &HwpDocument| doc.render_page_pdf_native(page).unwrap();
                assert!(pdf(&painted) == pdf(&laid_out), "{file}: PDF");

                // A color of some letters divides a run. The engine rounds the width of each run,
                // thus this can need a page layout.
                let edit = |doc: &mut HwpDocument| {
                    let green = r##"{"textColor":"#00aa00"}"##;
                    doc.apply_char_format_native(s, p, 2, 6, green).unwrap();
                };
                edit(&mut painted);
                in_batch(&mut laid_out, edit);
                assert_same(&painted, &laid_out, &format!("{file}: some letters"));

                // The new runs are in the next page layout too.
                for doc in [&mut painted, &mut laid_out] {
                    doc.insert_text_native(s, p, 4, "가나").unwrap();
                }
                assert_same(&painted, &laid_out, &format!("{file}: letters after it"));
                rebuild(&mut painted);
                rebuild(&mut laid_out);
                assert_same(&painted, &laid_out, &format!("{file}: rebuild"));
            });
        }
    });
}

#[test]
fn undo_and_redo_of_a_color_give_the_pages_from_before() {
    let file = FILES[1];
    let mut doc = open(file);
    let places = text_paragraphs(&doc, false);
    let (s, p) = places[places.len() / 2];
    let end = length(&doc, s, p);
    let original = pages(&doc);
    let runs = doc.get_char_shape_runs_native(s, p, 0, end).unwrap();
    let snapshot = doc.save_snapshot_native();
    doc.apply_char_format_native(s, p, 2, 6, RED).unwrap();
    let red = pages(&doc);
    assert!(original != red);
    let red_runs = doc.get_char_shape_runs_native(s, p, 0, end).unwrap();

    for (runs, pages_then) in [(&runs, &original), (&red_runs, &red), (&runs, &original)] {
        let edit = |doc: &mut HwpDocument| {
            doc.set_char_shape_runs_native(s, p, 0, end, runs).unwrap();
        };
        assert_eq!(placed(&mut doc, edit), 0);
        assert!(pages(&doc) == *pages_then);
    }
    doc.apply_char_format_native(s, p, 2, 6, RED).unwrap();
    doc.restore_snapshot_native(snapshot).unwrap();
    assert!(pages(&doc) == original);
}

#[test]
fn a_color_of_a_numbered_paragraph_keeps_its_number() {
    for file in NUMBERED {
        let (mut painted, mut laid_out) = (open(file), open(file));
        let places = text_paragraphs(&painted, true);
        let (s, p) = places[places.len() / 2];
        // The first letter gives its color to the number.
        let end = length(&painted, s, p);
        let edit = |doc: &mut HwpDocument| {
            doc.apply_char_format_native(s, p, 0, end, RED).unwrap();
        };
        assert_eq!(placed(&mut painted, edit), 0, "{file}");
        in_batch(&mut laid_out, edit);
        assert_same(&painted, &laid_out, file);
    }
}

#[test]
fn a_color_in_a_cell_and_in_a_header_gives_the_pages_of_a_page_layout() {
    let (mut cells, mut headers) = (0, 0);
    for file in FILES.into_iter().chain(WITH_HEADER) {
        let (mut painted, mut laid_out) = (open(file), open(file));
        let mut cell = None;
        let mut header = None;
        for (s, section) in painted.document().sections.iter().enumerate() {
            for (p, para) in section.paragraphs.iter().enumerate() {
                for (c, control) in para.controls.iter().enumerate() {
                    match control {
                        Control::Table(table) => {
                            let long = |cell: &rhwp::model::table::Cell| {
                                cell.paragraphs[0].text.chars().count() >= 4
                            };
                            if let Some(index) = table.cells.iter().position(long) {
                                cell = cell.or(Some((s, p, c, index)));
                            }
                        }
                        Control::Header(content) => {
                            let long = |para: &rhwp::model::paragraph::Paragraph| {
                                para.text.chars().count() >= 3
                            };
                            if let Some(index) = content.paragraphs.iter().position(long) {
                                let apply = match content.apply_to {
                                    HeaderFooterApply::Both => 0,
                                    HeaderFooterApply::Even => 1,
                                    HeaderFooterApply::Odd => 2,
                                };
                                header = header.or(Some((s, apply, index)));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if let Some((s, p, c, index)) = cell {
            cells += 1;
            let edit = |doc: &mut HwpDocument| {
                doc.apply_char_format_in_cell_native(s, p, c, index, 0, 1, 3, RED)
                    .unwrap();
            };
            edit(&mut painted);
            in_batch(&mut laid_out, edit);
            assert_same(&painted, &laid_out, &format!("{file}: cell"));
        }
        if let Some((s, apply, index)) = header {
            headers += 1;
            let edit = |doc: &mut HwpDocument| {
                doc.apply_char_format_in_header_footer_native(
                    s, true, apply, index, 0, index, 2, RED,
                )
                .unwrap();
            };
            edit(&mut painted);
            in_batch(&mut laid_out, edit);
            assert_same(&painted, &laid_out, &format!("{file}: header"));
        }
    }
    assert!(cells > 0, "no file has text in a cell");
    assert!(headers > 0, "no file has text in a header");
}
