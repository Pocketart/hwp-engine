//! A batch of formats resolves the styles of the document once for each change of the style
//! tables. The oracle is the same work without a batch, where each command makes everything new.
//! The document is made here, so no coordinate of a printed page is pinned.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::thread_styles_resolved;
use rhwp::model::control::Control;
use rhwp::renderer::font_environment::FontEnvironment;
use rhwp::wasm_api::HwpDocument;

const ROWS: usize = 20;
const COLUMNS: usize = 5;
const CELLS: usize = ROWS * COLUMNS;
const WORDS: &str = "가나다 라마바사 아자차 카타파하 abc 12 ";

struct Sheet {
    doc: HwpDocument,
    host: usize,
    control: usize,
}

/// Makes the styles, lines, measurements and pages of the full document again. A change of the
/// fonts does this. The second change gives the first fonts back.
fn rebuild(doc: &mut HwpDocument) {
    let fonts = FontEnvironment::from_json(r#"{"id":"other","substitutions":{}}"#).unwrap();
    assert!(doc.set_font_environment(Some(fonts)).unwrap());
    assert!(doc.set_font_environment(None).unwrap());
}

/// A table of 100 cells with text of different lengths, and text before and after it.
fn sheet() -> Sheet {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    for para in 0..5 {
        doc.insert_text_native(0, para, 0, WORDS).unwrap();
        doc.split_paragraph_native(0, para, WORDS.chars().count(), None)
            .unwrap();
    }
    doc.create_table_ex_native(0, 3, 0, ROWS as u16, COLUMNS as u16, false, None, None)
        .unwrap();
    let (host, control) = doc.document().sections[0]
        .paragraphs
        .iter()
        .enumerate()
        .find_map(|(para, paragraph)| {
            let control = paragraph
                .controls
                .iter()
                .position(|control| matches!(control, Control::Table(_)))?;
            Some((para, control))
        })
        .unwrap();
    for cell in 0..CELLS {
        let text = WORDS.repeat(1 + cell * 3 % 4);
        doc.insert_text_in_cell_native(0, host, control, cell, 0, 0, &text)
            .unwrap();
    }
    Sheet { doc, host, control }
}

impl Sheet {
    fn letters(&mut self, cell: usize, props: &str) {
        let end = self.text_length(cell);
        self.doc
            .apply_char_format_in_cell_native(0, self.host, self.control, cell, 0, 0, end, props)
            .unwrap();
    }

    fn paragraph(&mut self, cell: usize, props: &str) {
        self.doc
            .apply_para_format_in_cell_native(0, self.host, self.control, cell, 0, props)
            .unwrap();
    }

    fn text_length(&self, cell: usize) -> usize {
        let Control::Table(table) =
            &self.doc.document().sections[0].paragraphs[self.host].controls[self.control]
        else {
            panic!("no table");
        };
        table.cells[cell].paragraphs[0].text.chars().count()
    }

    fn batch(&mut self, work: impl FnOnce(&mut Self)) {
        self.doc.begin_batch_native().unwrap();
        work(self);
        self.doc.end_batch_native().unwrap();
    }

    fn pages(&self) -> Vec<String> {
        (0..self.doc.page_count())
            .map(|page| self.doc.get_page_layer_tree_native(page).unwrap())
            .collect()
    }
}

fn assert_same(left: &Sheet, right: &Sheet, what: &str) {
    assert!(left.pages() == right.pages(), "{what}: other pages");
    assert!(
        left.doc.export_hwp_native().unwrap() == right.doc.export_hwp_native().unwrap(),
        "{what}: another HWP file"
    );
    assert!(
        left.doc.export_hwpx_native().unwrap() == right.doc.export_hwpx_native().unwrap(),
        "{what}: another HWPX file"
    );
}

/// Does `work` with a batch and without one, and compares the two documents and a full rebuild.
fn check(what: &str, work: impl Fn(&mut Sheet)) -> Sheet {
    let original = sheet();
    let mut together = sheet();
    let mut one_by_one = sheet();
    together.batch(&work);
    work(&mut one_by_one);
    assert!(
        together.doc.export_hwp_native().unwrap() != original.doc.export_hwp_native().unwrap(),
        "{what}: no change"
    );
    assert_same(&together, &one_by_one, what);
    rebuild(&mut one_by_one.doc);
    assert_same(&together, &one_by_one, what);
    together
}

#[test]
fn bold_on_many_cells_resolves_the_styles_a_fixed_number_of_times() {
    let work = |cells: usize| {
        let mut sheet = sheet();
        let before = thread_styles_resolved();
        sheet.batch(|sheet| {
            for cell in 0..cells {
                sheet.letters(cell, r#"{"bold":true}"#);
            }
        });
        thread_styles_resolved() - before
    };
    let (few, many) = (work(3), work(CELLS));
    assert_eq!(few, many);
    assert!(many <= 4, "{many}");
}

#[test]
fn a_batch_gives_the_result_of_the_commands_one_by_one() {
    for props in [
        r#"{"bold":true}"#,
        r#"{"fontSize":1700}"#,
        r#"{"fontName":"궁서"}"#,
        r##"{"textColor":"#ff0000"}"##,
    ] {
        check(props, |sheet| {
            for cell in 0..CELLS {
                sheet.letters(cell, props);
            }
        });
    }
    for props in [
        r#"{"alignment":"right"}"#,
        r#"{"lineSpacing":230,"lineSpacingType":"Percent"}"#,
        r#"{"headType":"Number","numberingId":1,"paraLevel":0}"#,
    ] {
        check(props, |sheet| {
            for cell in 0..CELLS {
                sheet.paragraph(cell, props);
            }
        });
    }
}

/// The second value is a new entry of the style table, and the third value is a known one.
#[test]
fn the_last_of_several_formats_wins() {
    let sheet = check("three sizes", |sheet| {
        for size in [900, 2400, 1700] {
            for cell in 0..CELLS {
                sheet.letters(cell, &format!(r#"{{"fontSize":{size}}}"#));
            }
        }
        for alignment in ["right", "center"] {
            for cell in 0..CELLS / 2 {
                sheet.paragraph(cell, &format!(r#"{{"alignment":"{alignment}"}}"#));
            }
        }
    });
    let expected = check("one size", |sheet| {
        for cell in 0..CELLS {
            sheet.letters(cell, r#"{"fontSize":1700}"#);
        }
        for cell in 0..CELLS / 2 {
            sheet.paragraph(cell, r#"{"alignment":"center"}"#);
        }
    });
    assert!(sheet.pages() == expected.pages());
}

/// Numbers depend on the paragraphs before, thus also on a paragraph that lost its number.
#[test]
fn numbers_are_correct_after_a_number_goes_away() {
    check("numbers", |sheet| {
        for cell in 0..CELLS {
            sheet.paragraph(
                cell,
                r#"{"headType":"Number","numberingId":1,"paraLevel":0}"#,
            );
        }
        for cell in (0..CELLS).step_by(3) {
            sheet.paragraph(cell, r#"{"headType":"None"}"#);
            sheet.letters(cell, r#"{"bold":true}"#);
        }
    });
}

/// This changes an entry of the style tables in place or gives the style another entry. No
/// command of the formats tells the batch about it.
#[test]
fn a_batch_sees_a_change_of_an_existing_style() {
    let sheet = check("style", |sheet| {
        for cell in 0..CELLS / 2 {
            sheet.letters(cell, r#"{"italic":true}"#);
        }
        assert!(sheet.doc.update_style_shapes(
            0,
            r#"{"fontSize":2000}"#,
            r#"{"alignment":"right"}"#
        ));
        for cell in CELLS / 2..CELLS {
            sheet.letters(cell, r#"{"italic":true}"#);
        }
    });
    let style = &sheet.doc.document().doc_info.styles[0];
    let shape = &sheet.doc.document().doc_info.char_shapes[usize::from(style.char_shape_id)];
    assert_eq!(shape.base_size, 2000);
}

#[test]
fn undo_and_redo_of_a_batch_give_the_two_documents() {
    let original = sheet();
    let mut sheet = sheet();
    let work = |sheet: &mut Sheet| {
        for cell in 0..CELLS {
            sheet.letters(cell, r#"{"fontSize":1700}"#);
        }
    };
    let before = sheet.doc.save_snapshot_native();
    sheet.batch(work);
    let after = sheet.doc.save_snapshot_native();
    let formatted = sheet.pages();
    let file = sheet.doc.export_hwp_native().unwrap();
    sheet.doc.restore_snapshot_native(before).unwrap();
    assert!(sheet.pages() == original.pages(), "undo");
    assert!(sheet.doc.export_hwp_native().unwrap() == original.doc.export_hwp_native().unwrap());
    sheet.doc.restore_snapshot_native(after).unwrap();
    assert!(sheet.pages() == formatted, "redo");
    assert!(sheet.doc.export_hwp_native().unwrap() == file);
}
