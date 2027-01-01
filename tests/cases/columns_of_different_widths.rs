//! A section can have columns of different widths. Each line has the width of the column in which it is.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::document_core::DocumentCore;
use rhwp::model::control::Control;
use rhwp::model::page::ColumnDef;
use rhwp::renderer::page_layout::PageLayoutInfo;
use serde_json::{json, Value};

/// The width of the text on a new page is 42520 (150 mm). The gap is 8 mm.
const LEFT: [(i64, i64); 2] = [(13417, 2268), (26835, 0)];
const RIGHT: [(i64, i64); 2] = [(26835, 2268), (13417, 0)];

fn columns(sizes: &[(i64, i64)]) -> String {
    let columns: Vec<_> = sizes
        .iter()
        .map(|(width, gap)| json!({"width": width, "gap": gap}))
        .collect();
    json!({"columnCount": sizes.len(), "columnType": 0, "columns": columns}).to_string()
}

/// Paragraphs of 1 to 9 sentences, so that some of them begin in one column and end in the next one.
fn document(paragraphs: usize) -> DocumentCore {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    core.begin_batch_native().unwrap();
    for paragraph in 0..paragraphs {
        if paragraph > 0 {
            core.insert_paragraph_native(0, paragraph).unwrap();
        }
        let text = "너비가 다른 단에 들어가는 문장입니다. ".repeat(1 + paragraph * 7 % 9);
        core.insert_text_native(0, paragraph, 0, &format!("{paragraph}) {text}"))
            .unwrap();
    }
    core.end_batch_native().unwrap();
    core
}

fn definition(core: &DocumentCore) -> ColumnDef {
    core.document().sections[0]
        .paragraphs
        .iter()
        .flat_map(|para| &para.controls)
        .find_map(|control| match control {
            Control::ColumnDef(def) => Some(def.clone()),
            _ => None,
        })
        .unwrap()
}

fn letters(core: &DocumentCore) -> usize {
    core.document().sections[0]
        .paragraphs
        .iter()
        .flat_map(|para| para.text.chars())
        .filter(|letter| !letter.is_whitespace())
        .count()
}

/// Each text of each page is in one column, a column of this width is full of text, and no letter is missing.
fn assert_in_columns(core: &DocumentCore, when: &str) {
    let page_def = &core.document().sections[0].section_def.page_def;
    let areas = PageLayoutInfo::from_page_def_default(page_def, &definition(core)).column_areas;
    let mut seen = 0;
    let mut most = vec![0.0f64; areas.len()];
    for page in 0..core.page_count() {
        let layout: Value =
            serde_json::from_str(&core.get_page_text_layout_native(page).unwrap()).unwrap();
        for run in layout["runs"].as_array().unwrap() {
            let text = run["text"].as_str().unwrap();
            seen += text
                .chars()
                .filter(|letter| !letter.is_whitespace())
                .count();
            if text.trim().is_empty() {
                continue;
            }
            let (x, w) = (run["x"].as_f64().unwrap(), run["w"].as_f64().unwrap());
            let column = areas
                .iter()
                .enumerate()
                .filter(|(_, area)| x >= area.x - 1.0)
                .max_by(|(_, one), (_, other)| one.x.total_cmp(&other.x))
                .map(|(column, _)| column)
                .unwrap_or_else(|| {
                    panic!("{when}: page {page} has text before the columns: {run}")
                });
            let area = &areas[column];
            // A space at the end of a line can hang out.
            assert!(
                x + w <= area.x + area.width + 8.0,
                "{when}: page {page}, column {column} ends at {}, but this text at {}: {run}",
                area.x + area.width,
                x + w,
            );
            most[column] = most[column].max((x + w - area.x) / area.width);
        }
    }
    assert_eq!(seen, letters(core), "{when}: letters on the pages");
    for (column, most) in most.iter().enumerate() {
        assert!(
            *most > 0.9,
            "{when}: the longest line of column {column} is {most}"
        );
    }
}

#[test]
fn each_line_has_the_width_of_its_column() {
    for sizes in [
        &LEFT[..],
        &RIGHT[..],
        &[(9000, 1500), (20520, 1500), (10000, 0)][..],
    ] {
        let mut core = document(60);
        core.set_column_layout_native(0, &columns(sizes)).unwrap();
        assert_in_columns(&core, &format!("{sizes:?}"));

        let shown: Value =
            serde_json::from_str(&core.get_column_layout_native(0).unwrap()).unwrap();
        assert_eq!(shown["sameWidth"], false);
        for (index, (width, gap)) in sizes.iter().enumerate() {
            let column = &shown["columns"][index];
            assert!(
                (column["width"].as_i64().unwrap() - width).abs() <= 8,
                "{shown}"
            );
            assert!(
                (column["gap"].as_i64().unwrap() - gap).abs() <= 8,
                "{shown}"
            );
        }
    }
}

/// Hancom's program writes these parts for its two forms with a narrow column, on a new page with a gap of 8 mm.
#[test]
fn the_parts_are_those_of_hancoms_program() {
    for (sizes, widths) in [(LEFT, [10339, 20682]), (RIGHT, [20680, 10341])] {
        let mut core = document(1);
        core.set_column_layout_native(0, &columns(&sizes)).unwrap();
        let def = definition(&core);
        assert_eq!(def.widths, widths);
        assert_eq!(def.gaps, [1747, 0]);
        assert!(def.proportional_widths && !def.same_width);
    }
}

#[test]
fn text_that_goes_to_the_next_column_takes_its_width() {
    let mut core = document(60);
    core.set_column_layout_native(0, &columns(&LEFT)).unwrap();
    for (paragraph, text) in [
        (0, "새 문장이 앞에 들어갑니다. "),
        (3, "또 하나. "),
        (20, "끝. "),
    ] {
        core.insert_text_native(0, paragraph, 0, &text.repeat(6))
            .unwrap();
        assert_in_columns(&core, &format!("text in paragraph {paragraph}"));
    }
    core.delete_range_native(0, 0, 0, 5, 0, None).unwrap();
    assert_in_columns(&core, "delete");
    core.split_paragraph_native(0, 2, 10, None).unwrap();
    assert_in_columns(&core, "return");
}

#[test]
fn a_saved_file_keeps_the_widths_the_direction_and_the_line_between_the_columns() {
    let mut core = document(30);
    let mut wanted: Value = serde_json::from_str(&columns(&RIGHT)).unwrap();
    wanted["direction"] = json!(1);
    wanted["separatorType"] = json!(1);
    wanted["separatorWidth"] = json!(3);
    wanted["separatorColor"] = json!("#1F4E79");
    core.set_column_layout_native(0, &wanted.to_string())
        .unwrap();
    let before = core.get_column_layout_native(0).unwrap();
    for bytes in [
        core.export_hwp_native().unwrap(),
        core.export_hwpx_native().unwrap(),
    ] {
        let saved = DocumentCore::from_bytes(&bytes).unwrap();
        let mut old: Value = serde_json::from_str(&before).unwrap();
        let mut new: Value =
            serde_json::from_str(&saved.get_column_layout_native(0).unwrap()).unwrap();
        // The file has no gap for all columns if each column has its own.
        old["spacing"].take();
        new["spacing"].take();
        assert_eq!(new, old);
        assert_eq!(saved.page_count(), core.page_count());
        assert_in_columns(&saved, "saved");

        // The command line program sets the fonts before the first layout.
        let mut waiting = DocumentCore::from_bytes_before_layout(&bytes).unwrap();
        let fonts = json!({"id": "test", "substitutions": {}});
        waiting
            .set_font_environment(Some(serde_json::from_value(fonts).unwrap()))
            .unwrap();
        assert!(waiting.finish_opening());
        assert_eq!(waiting.page_count(), core.page_count());
        assert_in_columns(&waiting, "the layout comes after the opening");
    }
}

#[test]
fn columns_of_one_width_are_the_same_as_with_the_old_function() {
    let mut old = document(40);
    old.set_column_def_native(0, 3, 0, true, 1134).unwrap();
    let mut new = document(40);
    new.set_column_layout_native(0, &columns(&LEFT)).unwrap();
    new.set_column_layout_native(0, r#"{"columnCount":3,"spacing":1134}"#)
        .unwrap();
    assert_eq!(definition(&new), definition(&old));
    assert_eq!(new.page_count(), old.page_count());
    for page in 0..old.page_count() {
        assert_eq!(
            new.get_page_text_layout_native(page).unwrap(),
            old.get_page_text_layout_native(page).unwrap()
        );
    }
}

/// The page and the place (px) of each text that starts with one of these signs.
fn tops(core: &DocumentCore, sign: char) -> Vec<(u32, f64, f64)> {
    let mut found = Vec::new();
    for page in 0..core.page_count() {
        let layout: Value =
            serde_json::from_str(&core.get_page_text_layout_native(page).unwrap()).unwrap();
        for run in layout["runs"].as_array().unwrap() {
            if run["text"].as_str().unwrap().starts_with(sign) {
                let place = |axis: &str| run[axis].as_f64().unwrap();
                found.push((page, place("y"), place("y") + place("h")));
            }
        }
    }
    found
}

/// A list of words, each with its text. A column break is before each word and each text.
fn words_with_text(columns: &Value) -> DocumentCore {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    core.set_column_layout_native(0, &columns.to_string())
        .unwrap();
    let mut para = 0;
    let mut add = |core: &mut DocumentCore, text: &str, column_break: bool| {
        if para > 0 {
            let end = core.document().sections[0].paragraphs[para - 1]
                .text
                .chars()
                .count();
            if column_break {
                core.insert_column_break_native(0, para - 1, end).unwrap();
            } else {
                core.split_paragraph_native(0, para - 1, end, None).unwrap();
            }
        }
        core.insert_text_native(0, para, 0, text).unwrap();
        para += 1;
    };
    for word in 0..30 {
        add(&mut core, "@ 낱말", true);
        let text = "옆 단에 있는 설명입니다. ".repeat(1 + word * 5 % 11);
        add(&mut core, &format!("# {text}"), true);
        for _ in 0..word % 3 {
            add(&mut core, "% 다음 문단입니다.", false);
        }
    }
    core
}

/// Each band starts 4 mm below the lowest line of the band before it, no line is below the text area of its page, and no
/// letter is missing. `starts` has the first line of each band, as `tops` gives it.
fn assert_bands(core: &DocumentCore, starts: &[(u32, f64, f64)], when: &str) {
    let page_def = &core.document().sections[0].section_def.page_def;
    let body = PageLayoutInfo::from_page_def_default(page_def, &definition(core)).body_area;
    let mut lines = Vec::new();
    let mut seen = 0;
    for page in 0..core.page_count() {
        let layout: Value =
            serde_json::from_str(&core.get_page_text_layout_native(page).unwrap()).unwrap();
        for run in layout["runs"].as_array().unwrap() {
            let text = run["text"].as_str().unwrap();
            seen += text.chars().filter(|one| !one.is_whitespace()).count();
            let (top, height) = (run["y"].as_f64().unwrap(), run["h"].as_f64().unwrap());
            if !text.trim().is_empty() {
                assert!(
                    top + height <= body.y + body.height + 0.5,
                    "{when}: page {page} has a line that is too low: {run}"
                );
                lines.push((page, top, top + height));
            }
        }
    }
    assert_eq!(seen, letters(core), "{when}: letters on the pages");
    let gap = 1134.0 / 75.0;
    for (index, two) in starts.windows(2).enumerate() {
        let ((before, from, _), (page, top, _)) = (two[0], two[1]);
        // On a new page, the lines above this band are the rest of the band before it.
        let from = if before == page { from } else { body.y };
        let lowest = (lines.iter())
            .filter(|(at, y, _)| *at == page && *y >= from - 0.1 && *y < top - 0.1)
            .map(|(_, _, bottom)| *bottom)
            .fold(f64::NAN, f64::max);
        let wanted = if lowest.is_nan() {
            body.y
        } else {
            lowest + gap
        };
        assert!(
            (top - wanted).abs() < 0.5,
            "{when}: band {} on page {page} starts at {top}, not at {wanted}",
            index + 1
        );
    }
}

#[test]
fn a_word_and_its_text_are_beside_each_other_in_parallel_columns() {
    let mut wanted: Value = serde_json::from_str(&columns(&LEFT)).unwrap();
    wanted["columnType"] = json!(2);
    let core = words_with_text(&wanted);
    let saved = DocumentCore::from_bytes(&core.export_hwpx_native().unwrap()).unwrap();
    for sign in ['@', '#', '%'] {
        assert_eq!(tops(&core, sign), tops(&saved, sign), "{sign} after a save");
    }
    for (core, when) in [(&core, "edited"), (&saved, "saved")] {
        let (words, texts) = (tops(core, '@'), tops(core, '#'));
        assert_eq!((words.len(), texts.len()), (30, 30), "{when}");
        for (index, (word, text)) in words.iter().zip(&texts).enumerate() {
            assert_eq!(word, text, "{when}: word {index} and its text");
        }
        assert_eq!(tops(core, '%').len(), 30, "{when}");
        assert_bands(core, &words, when);
    }
}

/// In `배분 단`, each column break ends a band. The columns of a band have the same height, and the next band is below it.
#[test]
fn a_column_break_starts_a_new_band_in_balanced_columns() {
    let mut wanted: Value = serde_json::from_str(&columns(&LEFT)).unwrap();
    wanted["columnType"] = json!(1);
    let core = words_with_text(&wanted);
    let saved = DocumentCore::from_bytes(&core.export_hwpx_native().unwrap()).unwrap();
    for sign in ['@', '#', '%'] {
        assert_eq!(tops(&core, sign), tops(&saved, sign), "{sign} after a save");
    }
    for (core, when) in [(&core, "edited"), (&saved, "saved")] {
        let mut bands = tops(core, '@');
        bands.extend(tops(core, '#'));
        assert_eq!(bands.len(), 60, "{when}");
        bands.sort_by(|one, other| one.0.cmp(&other.0).then(one.1.total_cmp(&other.1)));
        assert!(
            core.page_count() <= 4,
            "{when}: {} pages",
            core.page_count()
        );
        assert_bands(core, &bands, when);
    }
}

/// Hancom's program saved these documents with their lines. After an edit, this engine makes the rows and bands itself. The
/// edit here changes nothing at the end, so each text must stay at its place.
#[test]
fn an_edit_keeps_the_rows_and_bands_of_hancoms_program() {
    let places = |core: &DocumentCore| -> Vec<(u32, String, i64, i64)> {
        let mut found = Vec::new();
        for page in 0..core.page_count() {
            let layout: Value =
                serde_json::from_str(&core.get_page_text_layout_native(page).unwrap()).unwrap();
            for run in layout["runs"].as_array().unwrap() {
                let place = |axis: &str| run[axis].as_f64().unwrap().round() as i64;
                let text = run["text"].as_str().unwrap().trim();
                if !text.is_empty() {
                    found.push((page, text.to_string(), place("x"), place("y")));
                }
            }
        }
        found
    };
    let mut wrong = Vec::new();
    for name in [
        "columns-balanced-rows",
        "columns-parallel-rows",
        "columns-parallel-spacing",
        "columns-parallel-long-word",
        "columns-parallel-three",
    ] {
        let mut of_hancom = Vec::new();
        for ending in ["hwp", "hwpx"] {
            let path = format!("samples/functions/{name}.{ending}");
            let mut core = DocumentCore::from_bytes(&std::fs::read(&path).unwrap()).unwrap();
            let opened = places(&core);
            core.insert_text_native(0, 0, 0, "가").unwrap();
            core.delete_text_native(0, 0, 0, 1).unwrap();
            let edited = places(&core);
            if of_hancom.is_empty() {
                of_hancom = opened.clone();
            }
            for (now, when) in [(opened, "opened"), (edited, "edited")] {
                let other: Vec<_> = (now.iter().zip(&of_hancom))
                    .filter(|(now, then)| now != then)
                    .collect();
                if now.len() != of_hancom.len() || !other.is_empty() {
                    let first = other.first();
                    wrong.push(format!("{path} {when}: {} lines, {first:?}", other.len()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_column_is_10_mm_wide_or_more() {
    let mut core = document(2);
    let before = core.get_column_layout_native(0).unwrap();
    for wrong in [
        columns(&[(2000, 0), (40520, 0)]),
        r#"{"columnCount":20}"#.into(),
        r#"{"columnCount":2,"columns":[{"width":100,"gap":0}]}"#.into(),
        r#"{"columnCount":2,"separatorColor":"red"}"#.into(),
        "2".into(),
    ] {
        assert!(core.set_column_layout_native(0, &wrong).is_err(), "{wrong}");
        assert_eq!(core.get_column_layout_native(0).unwrap(), before);
    }
}

/// An edit keeps the pages before it and after it, if it can. The balanced columns are on the last page only.
#[test]
fn an_edit_gives_the_pages_of_a_full_layout() {
    let pages = |core: &DocumentCore| -> Vec<String> {
        (0..core.page_count())
            .map(|page| core.get_page_text_layout_native(page).unwrap())
            .collect()
    };
    for kind in ["\"columnType\":0", "\"columnType\":1"] {
        let mut core = document(240);
        let wanted = columns(&LEFT).replace("\"columnType\":0", kind);
        core.set_column_layout_native(0, &wanted).unwrap();
        for (para, text) in [
            (0, "가".to_string()),
            (120, "문장 하나. ".repeat(12)),
            (239, "마지막 문단. ".repeat(20)),
            (60, "문장 하나. ".repeat(40)),
        ] {
            core.insert_text_native(0, para, 0, &text).unwrap();
            let kept = pages(&core);
            core.lay_out_all_sections_again();
            let new = pages(&core);
            assert!(kept.len() > 12, "{} pages", kept.len());
            let other: Vec<usize> = (0..kept.len().max(new.len()))
                .filter(|&page| kept.get(page) != new.get(page))
                .collect();
            assert!(
                other.is_empty(),
                "{kind}, edit in {para}: other pages {other:?}"
            );
        }
        assert_in_columns(&core, kind);
    }
}

/// `cargo test ... -- --ignored --nocapture` prints the time for a long document.
#[test]
#[ignore]
fn time_of_a_long_document() {
    let mut core = document(2000);
    let timed = |core: &mut DocumentCore, what: &str, edit: &dyn Fn(&mut DocumentCore)| {
        let start = std::time::Instant::now();
        edit(core);
        println!("{what}: {:?}, {} pages", start.elapsed(), core.page_count());
    };
    for (what, para) in [
        ("one column", 0),
        ("one column, a letter at the start", 0),
        ("one column, a letter at the end", 1999),
    ] {
        timed(&mut core, what, &|core| {
            core.insert_text_native(0, para, 0, "가").unwrap();
        });
    }
    for kind in ["\"columnType\":0", "\"columnType\":1"] {
        let wanted = columns(&LEFT).replace("\"columnType\":0", kind);
        timed(&mut core, "columns", &|core| {
            core.set_column_layout_native(0, &wanted).unwrap();
        });
        for (what, para) in [("a letter at the start", 0), ("a letter at the end", 1999)] {
            timed(&mut core, what, &|core| {
                core.insert_text_native(0, para, 0, "가").unwrap();
            });
        }
    }
}
