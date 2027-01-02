//! The editor shows text that is outside of its cell, because a person must see what the paper cuts. But the lines of a
//! divided cell that are on the page before are not such a text. The editor showed them again in the upper margin.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::wasm_api::HwpDocument;
use std::collections::HashMap;

/// The value of an attribute of this element.
fn value<'a>(element: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = element.split_once(&format!(" {name}=\""))?;
    Some(rest.split_once('"')?.0)
}

/// The heights of the letters of a page: all of them, and those that are not above the clip of their cell.
fn letters(svg: &str) -> [Vec<f64>; 2] {
    let (mut clips, mut groups) = (HashMap::new(), vec![f64::MIN]);
    let (mut all, mut shown, mut clip) = (Vec::new(), Vec::new(), "");
    for element in svg.split('<').skip(1) {
        let number = |name| value(element, name).and_then(|text| text.parse::<f64>().ok());
        if element.starts_with("clipPath") {
            clip = value(element, "id").unwrap();
        } else if element.starts_with("rect") && !clip.is_empty() {
            clips.insert(clip, number("y").unwrap());
        } else if element.starts_with("/clipPath") {
            clip = "";
        } else if element.starts_with("g>") || element.starts_with("g ") {
            let top = *groups.last().unwrap();
            let own = value(element, "clip-path")
                .and_then(|url| clips.get(url.trim_start_matches("url(#").trim_end_matches(')')));
            groups.push(own.map_or(top, |own| own.max(top)));
        } else if element.starts_with("/g>") {
            groups.pop();
        } else if element.starts_with("text") {
            // A letter with another width or angle has its place in the matrix.
            let matrix = value(element, "transform").and_then(|matrix| {
                let last = matrix.trim_end_matches(')').rsplit([' ', ',']).next()?;
                last.parse::<f64>().ok()
            });
            let Some(y) = number("y").map(|y| y + matrix.unwrap_or(0.0)) else {
                continue;
            };
            all.push(y);
            if y > *groups.last().unwrap() {
                shown.push(y);
            }
        }
    }
    [all, shown]
}

#[test]
fn the_lines_of_the_page_before_are_not_in_the_upper_margin() {
    for file in [
        "samples/issue3637/press_release_split_cell_nested_table.hwpx",
        "samples/long-nested-tables/merged-rows-329.hwpx",
    ] {
        let mut doc = HwpDocument::from_bytes(&std::fs::read(file).unwrap()).unwrap();
        let pages = |doc: &HwpDocument| -> Vec<[Vec<f64>; 2]> {
            (0..doc.page_count())
                .map(|page| letters(&doc.render_page_svg_native(page).unwrap()))
                .collect()
        };
        let on_paper = pages(&doc);
        // The editor starts with this option off.
        doc.set_clip_enabled(false);
        let in_editor = pages(&doc);
        let mut before = 0;
        for (page, ([all, paper], [_, editor])) in on_paper.iter().zip(&in_editor).enumerate() {
            before += all.len() - paper.len();
            assert_eq!(editor, paper, "{file}, page {}", page + 1);
        }
        // Without this, the test would prove nothing.
        assert!(before > 0, "{file}: no page has lines of the page before");
    }
}
