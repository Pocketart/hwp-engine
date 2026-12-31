//! Hancom's program (HWP for Mac 12.30.0) made the documents of `samples/contents_and_references`, with a table of
//! contents from its own dialog. This engine reads the same values and writes the same form.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::wasm_api::HwpDocument;

const HWPX: &str = "samples/contents_and_references/hancom-mac.hwpx";
const HWP: &str = "samples/contents_and_references/hancom-mac.hwp";

fn open(path: &str) -> HwpDocument {
    HwpDocument::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// The document after a save in each format.
fn saved(doc: &HwpDocument) -> [HwpDocument; 2] {
    [
        doc.export_hwpx_native().unwrap(),
        doc.export_hwp_native().unwrap(),
    ]
    .map(|bytes| HwpDocument::from_bytes(&bytes).unwrap())
}

fn paragraphs(doc: &HwpDocument) -> &[Paragraph] {
    &doc.document().sections[0].paragraphs
}

#[test]
fn the_caption_of_an_equation_has_its_number() {
    let numbers = |doc: &HwpDocument| -> Vec<u16> {
        let captions = paragraphs(doc)
            .iter()
            .flat_map(|paragraph| &paragraph.controls)
            .filter_map(|control| match control {
                Control::Equation(equation) => equation.caption.as_ref(),
                _ => None,
            });
        captions
            .flat_map(|caption| &caption.paragraphs)
            .flat_map(|paragraph| &paragraph.controls)
            .filter_map(|control| match control {
                Control::AutoNumber(number) => Some(number.assigned_number),
                _ => None,
            })
            .collect()
    };
    for path in [HWPX, HWP] {
        let doc = open(path);
        assert_eq!(numbers(&doc), [1], "{path}");
        for again in saved(&doc) {
            assert_eq!(numbers(&again), [1], "{path}");
        }
    }
}
