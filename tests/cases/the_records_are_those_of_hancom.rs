//! What this engine writes for a function is what Hancom's program writes for the same function.
//!
//! HWP 12.30 for Mac made the documents in `samples/functions` and `tests/fixtures/functions`. Each test makes the
//! function of such a document with the engine, saves it as HWP and as HWPX, and compares the records and the elements.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::document_core::DocumentCore;
use rhwp::model::control::Control;
use rhwp::parser::cfb_reader::decompress_stream;
use rhwp::parser::{record::Record, tags};
use std::io::{Cursor, Read};
use std::path::Path;

fn file(name: &str) -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folder = ["samples/functions", "tests/fixtures/functions"]
        .into_iter()
        .find(|folder| root.join(folder).join(name).exists())
        .unwrap_or_else(|| panic!("no file {name}"));
    std::fs::read(root.join(folder).join(name)).unwrap()
}

fn open(name: &str) -> DocumentCore {
    DocumentCore::from_bytes(&file(name)).unwrap()
}

fn stream(hwp: &[u8], path: &str) -> Vec<Record> {
    let mut parts = cfb::CompoundFile::open(Cursor::new(hwp)).unwrap();
    let mut raw = Vec::new();
    parts
        .open_stream(path)
        .unwrap()
        .read_to_end(&mut raw)
        .unwrap();
    Record::read_all(&decompress_stream(&raw).unwrap_or(raw)).unwrap()
}

/// The data of the controls with one of these names in the first section, and of the record with their names.
fn controls(hwp: &[u8], names: &[&str]) -> Vec<(String, Vec<u8>)> {
    let mut found: Vec<(String, Vec<u8>)> = Vec::new();
    let mut inside = false;
    for record in stream(hwp, "/BodyText/Section0") {
        if record.tag_id == tags::HWPTAG_CTRL_HEADER {
            let name: String = record.data[..4].iter().rev().map(|c| *c as char).collect();
            inside = names.contains(&name.as_str());
            if inside {
                found.push((name, record.data[4..].to_vec()));
            }
        } else if record.tag_id == tags::HWPTAG_CTRL_DATA && inside {
            found.push(("data".into(), record.data));
            inside = false;
        }
    }
    found
}

/// The elements with one of these names in a part of an HWPX file, without the numbers that each document has of its own.
fn elements(hwpx: &[u8], part: &str, names: &[&str]) -> Vec<String> {
    let mut parts = zip::ZipArchive::new(Cursor::new(hwpx)).unwrap();
    let mut xml = String::new();
    parts
        .by_name(part)
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    let mut found = Vec::new();
    let mut rest = xml.as_str();
    while let Some(start) = rest.find('<') {
        rest = &rest[start..];
        let name = rest[1..]
            .split([' ', '/', '>'])
            .next()
            .unwrap()
            .rsplit(':')
            .next()
            .unwrap();
        let mut end = rest.find('>').unwrap() + 1;
        if names.contains(&name) {
            if !rest[..end].ends_with("/>") {
                let closing = rest.find(&format!(":{name}>")).unwrap();
                end = closing + name.len() + 2;
            }
            let mut element = rest[..end].to_string();
            for own in [" id=\"", " fieldid=\"", " beginIDRef=\""] {
                if let Some(at) = element.find(own) {
                    let value = at + own.len();
                    let after = value + element[value..].find('"').unwrap() + 1;
                    element.replace_range(at..after, "");
                }
            }
            // Hancom's program writes these values for each field, and reads a field without them in the same way.
            found.push(
                element
                    .replace(" zorder=\"-1\"", "")
                    .replace(" metaTag=\"\"", ""),
            );
        }
        rest = &rest[end..];
    }
    found
}

/// The two texts are the same, but a number can differ by `most`.
fn assert_near(ours: &str, hancoms: &str, most: i64, what: &str) {
    let split = |text: &str| -> (String, Vec<i64>) {
        let (mut words, mut numbers, mut digits) = (String::new(), Vec::new(), String::new());
        for letter in text.chars().chain(['\0']) {
            if letter.is_ascii_digit() {
                digits.push(letter);
            } else {
                if !digits.is_empty() {
                    numbers.push(digits.parse().unwrap());
                    digits.clear();
                    words.push('#');
                }
                words.push(letter);
            }
        }
        (words, numbers)
    };
    let ((our_words, our_numbers), (their_words, their_numbers)) = (split(ours), split(hancoms));
    assert_eq!(our_words, their_words, "{what}");
    assert!(
        our_numbers
            .iter()
            .zip(&their_numbers)
            .all(|(our, their)| (our - their).abs() <= most),
        "{what}\nours:     {ours}\nHancom's: {hancoms}"
    );
}

/// The columns of a document of Hancom's program, as the editor asks for them. Sizes are HWPUNIT: 283.46 are 1 mm.
fn columns() -> Vec<(&'static str, String)> {
    let two = |more: &str| format!(r##"{{"columnCount":2,"spacing":2268{more}}}"##);
    let own = |more: &str| {
        format!(
            r##"{{"columnCount":2,"columns":[{{"width":13416,"gap":2268}},{{"width":26836,"gap":0}}]{more}}}"##
        )
    };
    vec![
        ("columns-left", own("")),
        (
            "columns-right",
            r##"{"columnCount":2,"columns":[{"width":26836,"gap":2268},{"width":13416,"gap":0}]}"##
                .into(),
        ),
        (
            "columns-own-widths",
            r##"{"columnCount":2,"columns":[{"width":11339,"gap":3402},{"width":27779,"gap":0}]}"##
                .into(),
        ),
        ("columns-from-right", own(r##","direction":1"##)),
        ("columns-facing", own(r##","direction":2"##)),
        ("columns-balanced", own(r##","columnType":1"##)),
        ("columns-parallel", two(r##","columnType":2"##)),
        (
            "columns-dashes",
            two(r##","separatorType":3,"separatorWidth":4"##),
        ),
        (
            "columns-double-line",
            two(r##","separatorType":8,"separatorWidth":9"##),
        ),
    ]
}

#[test]
fn the_columns_are_those_of_hancoms_program() {
    for (name, wanted) in columns() {
        let hancoms = controls(&file(&format!("{name}.hwp")), &["cold"])
            .remove(0)
            .1;
        let mut core = open("new-numbers.hwp");
        core.set_column_layout_native(0, &wanted).unwrap();
        let ours = controls(&core.export_hwp_native().unwrap(), &["cold"])
            .remove(0)
            .1;
        let words = |data: &[u8]| -> String {
            data.chunks(2)
                .map(|two| format!("{} ", u16::from_le_bytes([two[0], two[1]])))
                .collect()
        };
        assert_eq!(ours[..2], hancoms[..2], "{name}: the kind of the columns");
        assert_near(&words(&ours), &words(&hancoms), 4, name);
    }
}

/// The page and the place (px) of the first text of each paragraph.
fn starts(core: &DocumentCore) -> Vec<(String, u32, f64, f64)> {
    let mut found = Vec::new();
    for page in 0..core.page_count() {
        let layout: serde_json::Value =
            serde_json::from_str(&core.get_page_text_layout_native(page).unwrap()).unwrap();
        for run in layout["runs"].as_array().unwrap() {
            let text = run["text"].as_str().unwrap();
            let Some((number, _)) = text.split_once(") ") else {
                continue;
            };
            if number.parse::<u32>().is_ok() {
                let place = |axis: &str| run[axis].as_f64().unwrap();
                found.push((number.to_string(), page, place("x"), place("y")));
            }
        }
    }
    found
}

/// The documents of Hancom's program have the places of its PDF, as `the_public_documents_match_hancom` shows.
#[test]
fn the_text_is_where_hancoms_program_puts_it_after_a_change_of_the_columns() {
    let mut wrong = Vec::new();
    for (name, wanted) in columns() {
        let hancoms = starts(&open(&format!("{name}.hwp")));
        assert_eq!(hancoms.len(), 60, "{name}");
        let mut core = open("columns-dashes.hwp");
        core.set_column_layout_native(0, &wanted).unwrap();
        let ours = starts(&core);
        let other = hancoms
            .iter()
            .zip(&ours)
            .filter(|(their, our)| {
                (&their.0, their.1) != (&our.0, our.1)
                    || (their.2 - our.2).abs() > 1.0
                    || (their.3 - our.3).abs() > 1.0
            })
            .collect::<Vec<_>>();
        if ours.len() != 60 || !other.is_empty() {
            wrong.push(format!(
                "{name}: {} paragraphs, {} at another place, the first: {:?}",
                ours.len(),
                other.len(),
                other.first()
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_document_has_the_same_columns_in_both_formats() {
    for name in [
        "columns-left",
        "columns-own-widths",
        "columns-dashes",
        "columns-double-line",
        "columns-balanced",
        "columns-parallel",
        "columns-facing",
        "columns-from-right",
    ] {
        let [hwp, hwpx] = ["hwp", "hwpx"].map(|ending| open(&format!("{name}.{ending}")));
        assert_eq!(
            hwp.get_column_layout_native(0).unwrap(),
            hwpx.get_column_layout_native(0).unwrap(),
            "{name}"
        );
        let hancoms = elements(
            &file(&format!("{name}.hwpx")),
            "Contents/section0.xml",
            &["colPr"],
        );
        for core in [hwp, hwpx] {
            let ours = elements(
                &core.export_hwpx_native().unwrap(),
                "Contents/section0.xml",
                &["colPr"],
            );
            assert_near(&ours.concat(), &hancoms.concat(), 2, name);
        }
    }
}

#[test]
fn the_new_numbers_are_those_of_hancoms_program() {
    let names = ["nwno", "atno"];
    let hancoms = controls(&file("new-numbers.hwp"), &names);
    let mut core = open("new-numbers.hwp");
    let of_paragraph = |core: &DocumentCore, para: usize| -> usize {
        core.document().sections[0].paragraphs[para]
            .controls
            .iter()
            .filter(|control| matches!(control, Control::NewNumber(_)))
            .count()
    };
    let para = (0..9).find(|para| of_paragraph(&core, *para) == 6).unwrap();
    let kinds = ["쪽", "그림", "각주", "표", "미주", "수식"].map(|kind| format!("새 {kind} 번호"));
    assert_eq!(core.erase_control_codes_native(&kinds, None).unwrap(), 6);
    assert_eq!(of_paragraph(&core, para), 0);
    for (kind, number) in [
        ("page", 3),
        ("picture", 6),
        ("footnote", 5),
        ("table", 4),
        ("endnote", 7),
        ("equation", 8),
    ] {
        core.insert_new_number_of_kind_native(0, para, &[], 0, number, kind)
            .unwrap();
    }
    assert_eq!(
        controls(&core.export_hwp_native().unwrap(), &names),
        hancoms
    );
    let part = "Contents/section0.xml";
    assert_eq!(
        elements(&core.export_hwpx_native().unwrap(), part, &["newNum"]),
        elements(&file("new-numbers.hwpx"), part, &["newNum"]),
    );
}

/// The last 8 bytes of a field are its own numbers.
fn without_ids(controls: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    controls
        .into_iter()
        .map(|(name, mut data)| {
            if name.starts_with('%') {
                data.truncate(data.len() - 8);
            }
            (name, data)
        })
        .collect()
}

fn with_text(paragraphs: &[&str]) -> DocumentCore {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    for (index, text) in paragraphs.iter().enumerate() {
        if index > 0 {
            core.insert_paragraph_native(0, index).unwrap();
        }
        core.insert_text_native(0, index, 0, text).unwrap();
    }
    core
}

macro_rules! place {
    ($para:expr) => {
        &serde_json::from_value(serde_json::json!({"section": 0, "para": $para})).unwrap()
    };
}

#[test]
fn the_codes_for_the_date_and_the_name_are_those_of_hancoms_program() {
    let mut core = with_text(&["가나다라"]);
    core.add_code_field_native(place!(0), 0, 2, "fileName")
        .unwrap();
    core.add_code_field_native(place!(0), 2, 4, "date").unwrap();
    let names = ["%pat", "%dte"];
    let mut hancoms = without_ids(controls(&file("date-and-file-name.hwp"), &names));
    // The second one is the name with its folder. The editor knows no folder, so it does not offer this code.
    assert_eq!(hancoms.len(), 3);
    hancoms.remove(1);
    assert_eq!(
        without_ids(controls(&core.export_hwp_native().unwrap(), &names)),
        hancoms
    );
    let part = "Contents/section0.xml";
    let mut hancoms = elements(&file("date-and-file-name.hwpx"), part, &["fieldBegin"]);
    hancoms.remove(1);
    assert_eq!(
        elements(&core.export_hwpx_native().unwrap(), part, &["fieldBegin"]),
        hancoms
    );
}

#[test]
fn the_bookmarks_are_those_of_hancoms_program() {
    let mut core = with_text(&["AB", "책갈피로 묶을 글입니다."]);
    core.add_block_bookmark_native(place!(0), 0, 0, 2, "block")
        .unwrap();
    core.add_bookmark_at_native(place!(1), 0, "place").unwrap();
    let names = ["%bmk", "bokm"];
    assert_eq!(
        without_ids(controls(&core.export_hwp_native().unwrap(), &names)),
        without_ids(controls(&file("bookmarks.hwp"), &names))
    );
    let (part, names) = ("Contents/section0.xml", ["fieldBegin", "bookmark"]);
    assert_eq!(
        elements(&core.export_hwpx_native().unwrap(), part, &names),
        elements(&file("bookmarks.hwpx"), part, &names)
    );
}

#[test]
fn the_shape_of_the_comments_is_that_of_hancoms_program() {
    let mut core = with_text(&["AB"]);
    // 70 mm wide, the third kind of line, 0.6 mm.
    core.set_memo_shape_json(
        None,
        r##"{"width":19842,"lineType":2,"lineWidth":7,"lineColor":"#B6D7AE","fillColor":"#F0FFE9","activeColor":"#CFF1C7"}"##,
    )
    .unwrap();
    let shapes = |hwp: &[u8]| -> Vec<Vec<u8>> {
        stream(hwp, "/DocInfo")
            .into_iter()
            .filter(|record| record.tag_id == tags::HWPTAG_MEMO_SHAPE)
            .map(|record| record.data)
            .collect()
    };
    let hancoms = shapes(&file("comment-shape.hwp"));
    assert_eq!(hancoms.len(), 1);
    assert_eq!(shapes(&core.export_hwp_native().unwrap()), hancoms);
    let part = "Contents/header.xml";
    assert_eq!(
        elements(&core.export_hwpx_native().unwrap(), part, &["memoPr"]),
        elements(&file("comment-shape.hwpx"), part, &["memoPr"])
    );
}
