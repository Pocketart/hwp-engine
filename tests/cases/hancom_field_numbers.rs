//! Fields that name a paragraph or an object by its number, in the form that Hancom's program writes. A save must keep
//! the number, or the link goes nowhere.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::document_core::DocumentCore;
use rhwp::model::control::Control;
use rhwp::wasm_api::HwpDocument;
use std::io::{Cursor, Read, Write};

fn section_xml(bytes: &[u8]) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    archive
        .by_name("Contents/section0.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

/// Three paragraphs, `one`, `two` and `three`, after a change of the XML of the section.
fn document(edit: impl Fn(String) -> String) -> DocumentCore {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    doc.insert_text_native(0, 0, 0, "onetwothree").unwrap();
    doc.split_paragraph_native(0, 0, 3, None).unwrap();
    doc.split_paragraph_native(0, 1, 3, None).unwrap();
    let bytes = doc.export_hwpx_native().unwrap();
    let mut input = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let entry = input.by_index_raw(index).unwrap();
        if entry.name().unwrap() != "Contents/section0.xml" {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output
        .start_file(
            "Contents/section0.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    output
        .write_all(edit(section_xml(&bytes)).as_bytes())
        .unwrap();
    DocumentCore::from_bytes(&output.finish().unwrap().into_inner()).unwrap()
}

/// Puts a field around the text of a paragraph.
fn with_field(xml: &str, text: &str, kind: &str, parameters: &str) -> String {
    let old = format!("<hp:t>{text}</hp:t>");
    assert_eq!(xml.matches(&old).count(), 1);
    xml.replace(
        &old,
        &format!(
            "<hp:ctrl><hp:fieldBegin id=\"77\" type=\"{kind}\" name=\"\" editable=\"0\" dirty=\"1\" \
             zorder=\"-1\"><hp:parameters cnt=\"2\" name=\"\">{parameters}</hp:parameters></hp:fieldBegin>\
             </hp:ctrl>{old}<hp:ctrl><hp:fieldEnd beginIDRef=\"77\"/></hp:ctrl>"
        ),
    )
}

/// The paragraph that contains a text.
fn paragraph<'a>(xml: &'a str, text: &str) -> &'a str {
    let at = xml.find(&format!("<hp:t>{text}</hp:t>")).unwrap();
    &xml[xml[..at].rfind("<hp:p ").unwrap()..at]
}

#[test]
fn a_save_keeps_the_number_of_a_paragraph_that_a_link_names() {
    let core = document(|xml| {
        let start = paragraph(&xml, "three");
        let old = &start[..start.find(" paraPrIDRef").unwrap()];
        let xml = xml.replace(old, "<hp:p id=\"2\"");
        with_field(
            &xml,
            "one",
            "HYPERLINK",
            "<hp:integerParam name=\"Prop\">0</hp:integerParam>\
             <hp:stringParam name=\"Command\">?#2;0;1;0;</hp:stringParam>",
        )
    });
    let first = section_xml(&core.export_hwpx_native().unwrap());
    let hwp = DocumentCore::from_bytes(&core.export_hwp_native().unwrap()).unwrap();
    let second = section_xml(&hwp.export_hwpx_native().unwrap());
    for xml in [first, second] {
        assert!(xml.contains("?#2;0;1;0;"));
        assert_eq!(xml.matches("<hp:p id=\"2\"").count(), 1);
        assert!(paragraph(&xml, "three").starts_with("<hp:p id=\"2\""));
    }
}

#[test]
fn a_table_of_contents_keeps_its_properties_in_both_formats() {
    let command = "TableOfContents:set:140:ContentsMake:uint:31 ContentsStyles:wstring:0: ContentsLevel:int:2 \
                   ContentsAutoTabRight:int:0 ContentsLeader:int:3 ContentsHyperlink:bool:1  ";
    let parameters = format!(
        "<hp:integerParam name=\"Prop\">8</hp:integerParam>\
         <hp:stringParam name=\"Command\" xml:space=\"preserve\">{command}</hp:stringParam>"
    );
    let core = document(|xml| with_field(&xml, "one", "TABLEOFCONTENTS", &parameters));
    let hwp = DocumentCore::from_bytes(&core.export_hwp_native().unwrap()).unwrap();
    let field = hwp.document().sections[0].paragraphs[0]
        .controls
        .iter()
        .find_map(|control| match control {
            Control::Field(field) => Some(field),
            _ => None,
        })
        .unwrap();
    assert_eq!(field.extra_properties, 8);
    assert_eq!(field.command, command);
    let xml = section_xml(&hwp.export_hwpx_native().unwrap());
    assert!(xml.contains(&format!(
        "<hp:parameters cnt=\"2\" name=\"\">{parameters}</hp:parameters>"
    )));
}
