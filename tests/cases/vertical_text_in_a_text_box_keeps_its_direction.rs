//! Vertical text in a text box can have turned Latin letters (1, `VERTICAL`) or upright ones
//! (2, `VERTICALALL`). A save in the other format must keep the direction and the page.

use rhwp::model::control::Control;
use rhwp::DocumentCore;

fn open(bytes: &[u8]) -> DocumentCore {
    DocumentCore::from_bytes(bytes).unwrap()
}

fn read(path: &str) -> DocumentCore {
    open(&std::fs::read(path).unwrap())
}

fn directions(doc: &DocumentCore) -> Vec<u32> {
    doc.document()
        .sections
        .iter()
        .flat_map(|section| &section.paragraphs)
        .flat_map(|para| &para.controls)
        .filter_map(|control| match control {
            Control::Shape(shape) => shape.drawing()?.text_box.as_ref(),
            _ => None,
        })
        .map(|text_box| text_box.list_attr & 7)
        .collect()
}

fn set_direction(doc: &mut DocumentCore, direction: u32) {
    let section = &mut doc.document_mut().sections[0];
    section.raw_stream = None;
    for control in section.paragraphs.iter_mut().flat_map(|p| &mut p.controls) {
        if let Control::Shape(shape) = control {
            if let Some(text_box) = shape.drawing_mut().and_then(|d| d.text_box.as_mut()) {
                text_box.list_attr = text_box.list_attr & !7 | direction;
            }
        }
    }
}

/// The place of each piece of text on the page.
fn places(doc: &DocumentCore) -> Vec<(String, i64, i64)> {
    let layout: serde_json::Value =
        serde_json::from_str(&doc.get_page_text_layout_native(0).unwrap()).unwrap();
    let tenth = |value: &serde_json::Value| (value.as_f64().unwrap() * 10.0).round() as i64;
    layout["runs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|run| {
            let text = run["text"].as_str().unwrap().to_owned();
            (text, tenth(&run["x"]), tenth(&run["y"]))
        })
        .collect()
}

fn check(doc: &DocumentCore, expected: u32, name: &str) {
    assert_eq!(directions(doc), [expected], "{name}");
    let page = places(doc);
    assert!(!page.is_empty());
    let hwp = open(&doc.export_hwp_with_adapter().unwrap());
    let hwpx = open(&doc.export_hwpx_native().unwrap());
    let hwp_again = open(&hwpx.export_hwp_with_adapter().unwrap());
    let hwpx_again = open(&hwp.export_hwpx_native().unwrap());
    for (step, saved) in [
        ("HWP", &hwp),
        ("HWPX", &hwpx),
        ("HWPX, HWP", &hwp_again),
        ("HWP, HWPX", &hwpx_again),
    ] {
        assert_eq!(directions(saved), [expected], "{name}: {step}");
        assert_eq!(places(saved), page, "{name}: {step}");
    }
}

#[test]
fn each_direction_survives_a_save_in_both_formats() {
    for path in [
        "samples/hwpx/hancom-hwp/tbox-v-flow-01.hwp",
        "samples/hwpx/tbox-v-flow-01.hwpx",
    ] {
        check(&read(path), 2, path);
        for direction in [0, 1] {
            let mut doc = read(path);
            set_direction(&mut doc, direction);
            check(
                &open(&doc.export_hwpx_native().unwrap()),
                direction,
                &format!("{path} with direction {direction}"),
            );
        }
    }
}
