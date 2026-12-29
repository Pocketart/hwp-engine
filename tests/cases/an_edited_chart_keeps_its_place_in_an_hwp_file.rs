//! An HWPX file holds a chart two times: the chart, and an older object. A save as HWP writes
//! the older object. It must have the properties that the user gave to the chart.

use rhwp::model::control::Control;
use rhwp::model::shape::{OleShape, ShapeObject, TextWrap};
use rhwp::DocumentCore;

const CHART: (usize, usize, usize) = (0, 0, 2);
const EDIT: &str = r#"{"width":20000,"height":12000,"horzOffset":5000,"vertOffset":7000,
    "textWrap":"BehindText","description":"my chart","outerMarginLeft":300,"outerMarginTop":400}"#;

fn open(bytes: &[u8]) -> DocumentCore {
    DocumentCore::from_bytes(bytes).unwrap()
}

fn sample() -> DocumentCore {
    open(&std::fs::read("samples/chart/세로막대형/묶은세로막대형.hwpx").unwrap())
}

fn chart(doc: &DocumentCore) -> &OleShape {
    let (section, para, control) = CHART;
    match &doc.document().sections[section].paragraphs[para].controls[control] {
        Control::Shape(shape) => match shape.as_ref() {
            ShapeObject::Ole(ole) => ole,
            _ => panic!("not an OLE object"),
        },
        _ => panic!("not a shape"),
    }
}

fn edit(doc: &mut DocumentCore, properties: &str) {
    let (section, para, control) = CHART;
    doc.set_shape_properties_native(section, para, control, properties)
        .unwrap();
}

fn properties(ole: &OleShape) -> (u32, u32, u32, u32, TextWrap, String, i16, i16, i32) {
    let c = &ole.common;
    (
        c.width,
        c.height,
        c.horizontal_offset,
        c.vertical_offset,
        c.text_wrap,
        c.description.clone(),
        c.margin.left,
        c.margin.top,
        c.z_order,
    )
}

fn caption(doc: &DocumentCore) -> Option<String> {
    let caption = chart(doc).caption.as_ref()?;
    Some(caption.paragraphs[0].text.clone())
}

#[test]
fn a_save_as_hwp_keeps_the_properties_of_an_edited_chart() {
    let mut doc = sample();
    edit(&mut doc, EDIT);
    let expected = properties(chart(&doc));
    assert_eq!(
        (expected.0, expected.1, expected.2, expected.3, expected.4),
        (20000, 12000, 5000, 7000, TextWrap::BehindText)
    );
    assert_eq!(expected.5, "my chart");
    let page = doc.render_page_svg_native(0).unwrap();

    let hwpx = open(&doc.export_hwpx_native().unwrap());
    for (name, hwp) in [
        ("HWP", doc.export_hwp_with_adapter().unwrap()),
        ("HWPX, HWP", hwpx.export_hwp_with_adapter().unwrap()),
    ] {
        let saved = open(&hwp);
        let ole = chart(&saved);
        assert_eq!(properties(ole), expected, "{name}");
        assert!(
            saved.render_page_svg_native(0).unwrap() == page,
            "{name}: page"
        );
    }
}

#[test]
fn a_save_as_hwp_keeps_a_new_a_changed_and_a_removed_caption() {
    let mut doc = sample();
    assert_eq!(caption(&doc), None);
    edit(&mut doc, r#"{"hasCaption":true,"captionDirection":"Top"}"#);
    let added = caption(&doc).unwrap();
    let hwpx = open(&doc.export_hwpx_native().unwrap());
    for hwp in [&doc, &hwpx].map(|doc| doc.export_hwp_with_adapter().unwrap()) {
        assert_eq!(caption(&open(&hwp)), Some(added.clone()));
    }

    // This sample has a caption in both forms.
    let path = "samples/issue7406/7406_OLE__CHART.hwpx";
    let doc = open(&std::fs::read(path).unwrap());
    let (para, control) = doc.document().sections[0]
        .paragraphs
        .iter()
        .enumerate()
        .find_map(|(index, para)| {
            let with_caption = |c: &Control| match c {
                Control::Shape(shape) => match shape.as_ref() {
                    ShapeObject::Ole(ole) => ole.chart_id_ref.is_some() && ole.caption.is_some(),
                    _ => false,
                },
                _ => false,
            };
            Some((index, para.controls.iter().position(with_caption)?))
        })
        .unwrap();
    let direction = |doc: &DocumentCore| {
        let Control::Shape(shape) = &doc.document().sections[0].paragraphs[para].controls[control]
        else {
            panic!("not a shape")
        };
        let ShapeObject::Ole(ole) = shape.as_ref() else {
            panic!("not an OLE object")
        };
        ole.caption.as_ref().map(|caption| caption.direction)
    };
    for (change, expected) in [
        (r#"{"hasCaption":true,"captionDirection":"Left"}"#, true),
        (r#"{"hasCaption":false}"#, false),
    ] {
        let mut doc = open(&std::fs::read(path).unwrap());
        doc.set_shape_properties_native(0, para, control, change)
            .unwrap();
        let changed = direction(&doc);
        assert_eq!(changed.is_some(), expected);
        let saved = open(&doc.export_hwp_with_adapter().unwrap());
        assert_eq!(direction(&saved), changed);
    }
}
