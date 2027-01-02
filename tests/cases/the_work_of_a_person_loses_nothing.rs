//! The work of `measure/work/scenes.mjs` in the engine, with the same documents, places and texts: a person types paragraphs in
//! columns and in a table in a cell, formats sentences, moves a paragraph, pastes tables and fills a table with photos.
//! After each work, nothing is lost, each letter is on a page, and a saved file shows the same pages.
//!
//! `node measure/work/scenes.mjs --json > tests/fixtures/work/scenes.json` writes the texts and the places.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::wasm_api::HwpDocument;
use serde_json::{json, Value};

mod everything_in {
    include!("../common/everything_in.rs");
}
mod nothing_lost {
    include!("../common/nothing_lost.rs");
}
use nothing_lost::lost_letters::elsewhere;
use nothing_lost::{open, proof, Pages};

fn scenes() -> Value {
    serde_json::from_str(include_str!("../fixtures/work/scenes.json")).unwrap()
}

fn document(name: &str) -> HwpDocument {
    open(scenes()["files"][name].as_str().unwrap())
}

/// A text of the scenes, for example `places/law/target`.
fn text(path: &str) -> String {
    let all = scenes();
    let found = path
        .split('/')
        .fold(&all, |at, key| match key.parse::<usize>() {
            Ok(number) => &at[number],
            Err(_) => &at[key],
        });
    found
        .as_str()
        .unwrap_or_else(|| panic!("no text {path}"))
        .to_string()
}

/// The paragraphs that a person types at a place, for example `exam/korean`. The person removes the mistakes in the brackets.
fn typed(place: &str) -> String {
    let text = text(&format!("scripts/{place}"));
    let mut parts = text.split('{');
    let first = parts.next().unwrap().to_string();
    parts.fold(first, |all, part| all + part.split_once('}').unwrap().1)
}

/// The way through the tables: the control, the cell and the paragraph in it.
type CellPath = Vec<(usize, usize, usize)>;

/// The place of a letter: section, paragraph, the way through the tables, and the number of the letter.
#[derive(Clone, Debug)]
struct Place {
    section: usize,
    para: usize,
    path: CellPath,
    at: usize,
}

fn find(doc: &HwpDocument, text: &str) -> Place {
    fn letter(para: &Paragraph, text: &str) -> Option<usize> {
        para.text
            .find(text)
            .map(|byte| para.text[..byte].chars().count())
    }
    fn in_tables(para: &Paragraph, text: &str, path: &CellPath) -> Option<(CellPath, usize)> {
        for (c, control) in para.controls.iter().enumerate() {
            let Control::Table(table) = control else {
                continue;
            };
            for (n, cell) in table.cells.iter().enumerate() {
                for (p, para) in cell.paragraphs.iter().enumerate() {
                    let path: CellPath = path.iter().copied().chain([(c, n, p)]).collect();
                    let here = letter(para, text).map(|at| (path.clone(), at));
                    if let Some(found) = here.or_else(|| in_tables(para, text, &path)) {
                        return Some(found);
                    }
                }
            }
        }
        None
    }
    for (section, one) in doc.document().sections.iter().enumerate() {
        for (para, one) in one.paragraphs.iter().enumerate() {
            let here = letter(one, text).map(|at| (Vec::new(), at));
            if let Some((path, at)) = here.or_else(|| in_tables(one, text, &Vec::new())) {
                return Place {
                    section,
                    para,
                    path,
                    at,
                };
            }
        }
    }
    panic!("the document has no {text}")
}

/// Types word by word, so that the pages change as often as with a person.
fn write(doc: &mut HwpDocument, place: &mut Place, text: &str) {
    for word in text.split_inclusive([' ', '\n']) {
        let (letters, ends) = (word.trim_end_matches('\n'), word.ends_with('\n'));
        let Place {
            section,
            para,
            path,
            at,
        } = place.clone();
        if path.is_empty() {
            doc.insert_text_native(section, para, at, letters).unwrap();
        } else {
            doc.insert_text_in_cell_by_path(section, para, &path, at, letters)
                .unwrap();
        }
        place.at += letters.chars().count();
        if !ends {
            continue;
        }
        if path.is_empty() {
            doc.split_paragraph_native(section, para, place.at, None)
                .unwrap();
            place.para += 1;
        } else {
            doc.split_paragraph_in_cell_by_path(section, para, &path, place.at, None)
                .unwrap();
            place.path.last_mut().unwrap().2 += 1;
        }
        place.at = 0;
    }
}

/// As `proof`, and each text of a pasted table is in its own cell on the page, also after a save.
fn proof_of_cells(
    name: &str,
    doc: &mut HwpDocument,
    pages: Pages,
    act: impl FnOnce(&mut HwpDocument),
) {
    let before = elsewhere(doc);
    proof(name, doc, pages, act);
    let saved = HwpDocument::from_bytes(&doc.export_hwpx_native().unwrap()).unwrap();
    for (what, doc) in [("the document", &*doc), ("the saved file", &saved)] {
        let now = elsewhere(doc);
        assert!(
            now.len() <= before.len(),
            "{name}: {what} has texts in other cells: {now:#?}"
        );
    }
}

/// Makes an empty paragraph above a text of the body, as Return and the arrow up do.
fn empty_above(doc: &mut HwpDocument, text: &str) -> Place {
    let place = find(doc, text);
    assert!(place.path.is_empty(), "{text} is in a table");
    doc.split_paragraph_native(place.section, place.para, 0, None)
        .unwrap();
    Place { at: 0, ..place }
}

/// Copies the table that has a text, and pastes it above another text.
fn paste_table(doc: &mut HwpDocument, text: &str, above: &str) {
    let table = find(doc, text);
    let (control, ..) = table.path[0];
    doc.copy_control_native(table.section, table.para, &[], control)
        .unwrap();
    let to = empty_above(doc, above);
    doc.paste_control_native(to.section, to.para, 0).unwrap();
}

#[test]
fn paragraphs_in_two_columns() {
    let mut doc = document("exam");
    proof("work: columns", &mut doc, Pages::Count, |doc| {
        for language in ["english", "korean"] {
            let mut place = find(doc, &text(&format!("places/exam/{language}")));
            write(doc, &mut place, &typed(&format!("exam/{language}")));
        }
    });
}

#[test]
fn paragraphs_in_a_table_in_a_cell() {
    let mut doc = document("form");
    proof("work: cell", &mut doc, Pages::Text, |doc| {
        let mut place = find(doc, &text("places/form/cell"));
        place.at += text("places/form/cell").chars().count();
        write(doc, &mut place, &typed("cell"));
    });
}

/// The text of `samples/work/write-cell-form.hwp`, which HWP for Mac saved. Each line is on the same page as in HWP 12.30. The text
/// below the table in the cell makes room for it.
#[test]
fn a_table_in_a_cell_grows_as_in_hwp() {
    let mut doc = document("form");
    let mut place = find(&doc, &text("places/form/cell"));
    place.at += text("places/form/cell").chars().count();
    let typed = format!(
        "\n{}\n{}",
        text("texts/korean/0").trim_end(),
        text("texts/english/4").trim_end()
    );
    write(&mut doc, &mut place, &typed);
    let letters = |text: &str| -> String {
        let text = text.replace('㈜', "주").replace(['ᆞ', 'ㆍ'], "");
        text.chars().filter(|c| c.is_alphanumeric()).collect()
    };
    let pages = nothing_lost::lines_of_pages(&doc);
    let pages: Vec<String> = pages.iter().map(|lines| letters(&lines.concat())).collect();
    let hwp = include_str!("../fixtures/work/write-cell-form.txt").lines();
    let elsewhere: Vec<&str> = hwp
        .filter(|line| {
            let (page, text) = line.split_once('\t').unwrap();
            let page = pages.get(page.parse::<usize>().unwrap() - 1);
            !page.is_some_and(|page| page.contains(&letters(text)))
        })
        .collect();
    assert_eq!((doc.page_count(), elsewhere), (7, vec![]));
}

/// The text starts three lines above the end of a page, and the first Return divides a paragraph. Each new paragraph has its own text,
/// its place in the order, and the format of the paragraph before it.
#[test]
fn paragraphs_over_the_end_of_a_page_of_a_long_report() {
    let mut doc = document("report");
    proof("work: report", &mut doc, Pages::Text, |doc| {
        for place in ["body", "late"] {
            let place_text = text(&format!("places/report/{place}"));
            let first = find(doc, &place_text);
            let old = doc.document().sections[first.section].paragraphs[first.para].clone();
            let typed = typed(&format!("report/{place}"));
            write(doc, &mut first.clone(), &typed);

            let chars: Vec<char> = old.text.chars().collect();
            let start: String = chars[..first.at].iter().collect();
            let rest: String = chars[first.at..].iter().collect();
            let wanted = format!("{start}{typed}{rest}");
            let paragraphs = &doc.document().sections[first.section].paragraphs[first.para..];
            for (now, wanted) in paragraphs.iter().zip(wanted.split('\n')) {
                assert_eq!(now.text, wanted);
                assert_eq!(now.para_shape_id, old.para_shape_id, "{wanted}");
                assert_eq!(now.style_id, old.style_id, "{wanted}");
            }
        }
    });
}

#[test]
fn formats_of_paragraphs_with_notes() {
    let mut doc = document("press");
    proof("work: formats", &mut doc, Pages::Count, |doc| {
        let sentence = text("places/press/sentence");
        let Place {
            section, para, at, ..
        } = find(doc, &sentence);
        let end = at + sentence.chars().count();
        let color = json!({"textColor": "#c00000", "fontSize": 1400}).to_string();
        for format in [
            r#"{"bold":true}"#,
            r#"{"italic":true}"#,
            r#"{"underline":true}"#,
            &color,
        ] {
            doc.apply_char_format_native(section, para, at, end, format)
                .unwrap();
        }
        for n in 0..3 {
            let place = find(doc, &text(&format!("places/press/paragraphs/{n}")));
            let all = doc.document().sections[place.section].paragraphs[place.para]
                .text
                .chars()
                .count();
            doc.apply_char_format_native(place.section, place.para, 0, all, r#"{"bold":true}"#)
                .unwrap();
            let form = r#"{"alignment":"right","lineSpacing":200}"#;
            doc.apply_para_format_native(place.section, place.para, form)
                .unwrap();
        }
    });
}

#[test]
fn a_moved_paragraph() {
    let mut doc = document("law");
    proof("work: move", &mut doc, Pages::Count, |doc| {
        let [from, to] = [0, 1].map(|n| text(&format!("places/law/moved/{n}")));
        let (start, end) = (find(doc, &from), find(doc, &to));
        let end_at = end.at + to.chars().count();
        doc.copy_selection_native(start.section, start.para, 0, end.para, end_at)
            .unwrap();
        doc.delete_range_native(start.section, start.para, 0, end.para, end_at, None)
            .unwrap();
        let target = empty_above(doc, &text("places/law/target"));
        doc.paste_internal_native(target.section, target.para, 0)
            .unwrap();
    });
}

#[test]
fn a_small_table_below_itself() {
    let mut doc = document("insurance");
    proof_of_cells("work: small table", &mut doc, Pages::Count, |doc| {
        paste_table(
            doc,
            &text("places/insurance/table"),
            &text("places/insurance/below"),
        );
    });
}

#[test]
fn a_rich_table_below_itself() {
    let mut doc = document("form");
    proof_of_cells("work: rich table", &mut doc, Pages::Count, |doc| {
        paste_table(doc, &text("places/form/rich"), &text("places/form/below"));
    });
}

#[test]
fn a_table_of_three_pages_below_itself() {
    let mut doc = document("trip");
    proof_of_cells("work: large table", &mut doc, Pages::Count, |doc| {
        paste_table(doc, &text("places/trip/table"), &text("places/trip/below"));
    });
}

/// Each cell gets another picture, and a caption in the next paragraph.
#[test]
fn a_table_of_photos() {
    let mut doc = document("plan");
    let (rows, columns) = (3, 4);
    proof_of_cells("work: photos", &mut doc, Pages::Count, |doc| {
        let Place { section, para, .. } = empty_above(doc, &text("places/plan/photos"));
        doc.create_table_native(section, para, 0, rows, columns)
            .unwrap();
        let has_table = |para: usize| {
            let controls = &doc.document().sections[section].paragraphs[para].controls;
            controls
                .iter()
                .position(|one| matches!(one, Control::Table(_)))
        };
        let (para, control) = (para..para + 2)
            .find_map(|para| has_table(para).map(|c| (para, c)))
            .unwrap();
        for cell in 0..usize::from(rows * columns) {
            let mut png = std::io::Cursor::new(Vec::new());
            let color =
                |x: u32, y: u32| image::Rgb([(x * 5) as u8, (y * 7) as u8, (cell * 20) as u8]);
            let picture = image::RgbImage::from_fn(48, 36, color);
            picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
            let path = vec![(control, cell, 0)];
            let name = format!("photo {}", cell + 1);
            doc.insert_picture_in_text_native(
                section,
                para,
                &path,
                0,
                &png.into_inner(),
                (9600, 7200),
                (48, 36),
                "png",
                &name,
            )
            .unwrap();
            let mut place = Place {
                section,
                para,
                path,
                at: 1,
            };
            write(
                doc,
                &mut place,
                &format!("\n{}", text(&format!("texts/captions/{cell}"))),
            );
        }
    });
}
