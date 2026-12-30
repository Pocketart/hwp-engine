//! The engine lists the fonts that the pages ask for. The list is the one that the editor used to read from all pages
//! as JSON, and an edit builds only the pages with new content.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::thread_page_tree_builds;
use rhwp::paint::profile::RenderProfile;
use rhwp::paint::used_fonts::UsedFonts;
use rhwp::paint::LayerJsonOptions;
use rhwp::DocumentCore;
use serde_json::Value;

fn open(path: &str) -> DocumentCore {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// `collectHostFontRequests` of the editor, before it looks for the fonts of the host.
fn from_json(core: &DocumentCore) -> UsedFonts {
    let mut fonts = UsedFonts::default();
    for page in 0..core.page_count() {
        let options = LayerJsonOptions {
            omit_image_bytes: true,
            omit_font_bytes: true,
        };
        let json = core
            .get_canvas_page_layer_tree_with_options_native(page, RenderProfile::Screen, options)
            .unwrap();
        node(
            &serde_json::from_str::<Value>(&json).unwrap()["root"],
            &mut fonts,
        );
    }
    fonts
}

fn node(value: &Value, fonts: &mut UsedFonts) {
    match value["kind"].as_str().unwrap() {
        "group" => (value["children"].as_array().unwrap().iter()).for_each(|c| node(c, fonts)),
        "clipRect" | "clipPath" => node(&value["child"], fonts),
        _ => (value["ops"].as_array().unwrap().iter()).for_each(|op| paint(op, fonts)),
    }
}

fn paint(op: &Value, fonts: &mut UsedFonts) {
    let mut style = |family: &Value, style: &Value| {
        if let Some(family) = family.as_str().filter(|family| !family.is_empty()) {
            let is = |name: &str| style[name].as_bool().unwrap_or(false);
            fonts.text.insert((family.into(), is("bold"), is("italic")));
        }
    };
    let kind = op["type"].as_str().unwrap();
    match kind {
        "equation" => return equation(&op["layoutBox"], fonts),
        "textDecoration" => {
            let mark = &op["decoration"]["emphasis"];
            if mark.is_object() {
                style(
                    &mark["fontFamily"],
                    &serde_json::json!({"bold": mark["bold"]}),
                );
            }
            return;
        }
        "footnoteMarker" if op["style"].is_null() => style(&op["fontFamily"], &Value::Null),
        "textRun" | "charOverlap" | "footnoteMarker" => {
            style(&op["style"]["fontFamily"], &op["style"]);
        }
        _ => return,
    }
    if kind == "charOverlap" {
        let border = &op["composition"]["border"]["style"];
        style(&border["fontFamily"], border);
        for glyph in (op["composition"]["interior"]
            .as_array()
            .into_iter()
            .flatten())
        .take(9)
        {
            style(&glyph["style"]["fontFamily"], &glyph["style"]);
        }
    }
    if kind == "textRun" {
        for pair in op["glyphPaintFamilies"].as_array().into_iter().flatten() {
            style(&pair[1], &op["style"]);
        }
    }
    fonts.enclosed |= (op["text"].as_str().unwrap().chars())
        .any(|c| c == '\u{f012b}' || ('\u{f02b0}'..='\u{f02b9}').contains(&c));
}

/// Each `hancomGlyphs` below the box.
fn equation(value: &Value, fonts: &mut UsedFonts) {
    match value {
        Value::Object(fields) => {
            if fields.get("type").and_then(Value::as_str) == Some("hancomGlyphs") {
                fonts
                    .equations
                    .insert(fields["fontFamily"].as_str().unwrap().into());
            }
            fields.values().for_each(|v| equation(v, fonts));
        }
        Value::Array(values) => values.iter().for_each(|v| equation(v, fonts)),
        _ => {}
    }
}

/// A document of the host needs fonts for each of these.
const SAMPLES: [&str; 7] = [
    "samples/exam_math.hwp",
    "samples/k-water-rfp-2024.hwp",
    "samples/footnote-01.hwp",
    "samples/hwpctl_Action_Table__v1.1.hwp",
    "samples/basic/calendar_monthly.hwp",
    "samples/table-vpos-01.hwpx",
    "tests/fixtures/issue_7076/ship-collision-analysis-form.hwp",
];

#[test]
fn the_list_is_the_same_as_from_the_pages_as_json() {
    let mut all = UsedFonts::default();
    for path in SAMPLES {
        let core = open(path);
        let fonts = core.used_fonts().unwrap();
        assert_eq!(fonts, from_json(&core), "{path}");
        assert!(!fonts.text.is_empty(), "{path}");
        all.add(&fonts);
    }
    assert!(!all.equations.is_empty(), "no sample has an equation");
}

#[test]
fn symbols_and_marks_are_in_the_list() {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    core.insert_text_native(0, 0, 0, "가나다 \u{f012b} 라마바")
        .unwrap();
    let plain = core.used_fonts().unwrap();
    assert!(plain.enclosed);
    core.apply_char_format_native(0, 0, 0, 2, r#"{"emphasisDot":1,"bold":true}"#)
        .unwrap();
    let marked = core.used_fonts().unwrap();
    assert!(marked.text.len() > plain.text.len());
    assert_eq!(marked, from_json(&core));
}

#[test]
fn an_edit_builds_only_the_pages_with_new_content() {
    let mut core = open("samples/k-water-rfp-2024.hwp");
    let pages = u64::from(core.page_count());
    assert!(pages > 20);
    let builds = |core: &DocumentCore| {
        core.clear_render_caches();
        let before = thread_page_tree_builds();
        let fonts = core.used_fonts().unwrap();
        (thread_page_tree_builds() - before, fonts)
    };
    assert_eq!(builds(&core).0, pages);
    assert_eq!(builds(&core).0, 0);

    // A Return near the end moves the numbers of the paragraphs behind it.
    let section = core.document().sections.len() - 1;
    let para = (core.document().sections[section].paragraphs.iter())
        .rposition(|para| para.controls.is_empty() && para.text.chars().count() > 6)
        .unwrap();
    core.split_paragraph_native(section, para, 3, None).unwrap();
    if core.page_count() as u64 == pages {
        let (built, fonts) = builds(&core);
        assert!((1..pages / 2).contains(&built), "{built} of {pages}");
        assert_eq!(fonts, from_json(&core));
    }

    // A new format is in the list, and a font that no page needs any more is not.
    let before = core.used_fonts().unwrap();
    let undo = core.save_snapshot_native();
    core.apply_char_format_native(section, para, 0, 2, r#"{"bold":true,"italic":true}"#)
        .unwrap();
    let (built, with) = builds(&core);
    assert!((1..pages / 2).contains(&built), "{built} of {pages}");
    assert_ne!(with, before);
    assert_eq!(with, from_json(&core));
    core.restore_snapshot_native(undo).unwrap();
    assert_eq!(builds(&core).1, before);
}
