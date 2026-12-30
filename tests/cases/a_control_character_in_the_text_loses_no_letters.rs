//! In an HWP file, most codes below 32 start a control of eight units. Such a code in the text
//! must not take the seven letters after it with it.

use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::serializer::cfb_writer::serialize_hwp;
use rhwp::DocumentCore;

fn blank() -> DocumentCore {
    let mut doc = DocumentCore::new_empty();
    doc.create_blank_document_native().unwrap();
    doc
}

/// What the editor puts into the text for a code from the clipboard.
fn cleaned(code: u32) -> String {
    match code {
        0x09 => "\t".into(),
        0x0A..=0x0D => "\n".into(),
        0x1E | 0x1F => char::from_u32(code).unwrap().to_string(),
        _ => String::new(),
    }
}

/// U+001E and U+001F are blanks in an HWP file. The reader gives them a letter of their own.
fn reopened(text: &str) -> String {
    text.replace('\u{1E}', "\u{A0}")
        .replace('\u{1F}', "\u{2007}")
}

fn letters(text: &str) -> String {
    text.chars().filter(|ch| ch.is_alphanumeric()).collect()
}

/// The format of each letter, without the letters that are not in both texts.
fn formats(para: &Paragraph) -> Vec<(char, u32)> {
    para.text
        .chars()
        .enumerate()
        .filter(|(_, ch)| ch.is_alphanumeric())
        .map(|(at, ch)| (ch, para.char_shape_id_at(at).unwrap()))
        .collect()
}

#[test]
fn text_from_outside_keeps_its_letters_in_each_part_of_a_document() {
    for code in 1..32 {
        let input = format!("First line{}Second line", char::from_u32(code).unwrap());
        let expected = format!("First line{}Second line", cleaned(code));
        let count = expected.chars().count();
        let mut doc = blank();
        doc.create_table_native(0, 0, 0, 1, 1).unwrap();
        let (host, control) = doc.document().sections[0]
            .paragraphs
            .iter()
            .enumerate()
            .find_map(|(index, para)| {
                let table = |c: &Control| matches!(c, Control::Table(_));
                Some((index, para.controls.iter().position(table)?))
            })
            .unwrap();
        doc.create_header_footer_native(0, true, 0).unwrap();
        doc.create_header_footer_native(0, false, 0).unwrap();
        let body = doc.document().sections[0].paragraphs.len() - 1;
        let results = [
            doc.insert_text_native(0, body, 0, &input).unwrap(),
            doc.insert_text_in_cell_native(0, host, control, 0, 0, 0, &input)
                .unwrap(),
            doc.insert_text_in_header_footer_native(0, true, 0, 0, 0, &input)
                .unwrap(),
            doc.insert_text_in_header_footer_native(0, false, 0, 0, 0, &input)
                .unwrap(),
        ];
        // A header keeps its own marks for the page number and the name of the file.
        let is_mark = (0x15..=0x17).contains(&code);
        for (part, result) in results.iter().enumerate() {
            let result: serde_json::Value = serde_json::from_str(result).unwrap();
            let caret = count + usize::from(is_mark && part > 1);
            assert_eq!(result["charOffset"], caret, "U+{code:04X} part {part}");
        }
        let note: serde_json::Value =
            serde_json::from_str(&doc.insert_footnote_native(0, body, count).unwrap()).unwrap();
        let note_control = note["controlIdx"].as_u64().unwrap() as usize;
        let note_len = |doc: &DocumentCore| {
            let control = &doc.document().sections[0].paragraphs[body].controls[note_control];
            let Control::Footnote(note) = control else {
                panic!("no note")
            };
            note.paragraphs[0].text.chars().count()
        };
        let before = note_len(&doc);
        doc.insert_text_in_footnote_native(0, body, note_control, 0, before, &input)
            .unwrap();
        assert_eq!(note_len(&doc), before + count, "U+{code:04X} note");

        assert_eq!(doc.document().sections[0].paragraphs[body].text, expected);
        for bytes in [
            doc.export_hwp_with_adapter().unwrap(),
            doc.export_hwpx_native().unwrap(),
        ] {
            let doc = DocumentCore::from_bytes(&bytes).unwrap();
            let mut found = Vec::new();
            for para in &doc.document().sections[0].paragraphs {
                found.push(para.text.clone());
                for control in &para.controls {
                    let inner = match control {
                        Control::Table(table) => &table.cells[0].paragraphs,
                        Control::Header(header) => &header.paragraphs,
                        Control::Footer(footer) => &footer.paragraphs,
                        Control::Footnote(note) => &note.paragraphs,
                        _ => continue,
                    };
                    found.push(inner[0].text.clone());
                }
            }
            let kept = found
                .iter()
                .filter(|text| letters(text).ends_with("Secondline"))
                .count();
            assert_eq!(kept, 5, "U+{code:04X}: {found:?}");
        }
    }
}

#[test]
fn the_writer_leaves_out_a_control_character_and_keeps_the_formats() {
    for code in 1..32 {
        let ch = char::from_u32(code).unwrap();
        let mut doc = blank();
        doc.insert_text_native(0, 0, 0, "ab#cdefghijklm#nopq")
            .unwrap();
        for (start, end) in [(1, 3), (4, 6), (12, 16)] {
            doc.apply_char_format_native(0, 0, start, end, r#"{"bold":true}"#)
                .unwrap();
        }
        let mut model = doc.document().clone();
        let section = &mut model.sections[0];
        section.raw_stream = None;
        let para = &mut section.paragraphs[0];
        // A document from another source can have such a character in its text.
        para.text = para.text.replace('#', &ch.to_string());
        if code == 9 {
            continue; // A tab has another length and its own case.
        }
        let before = formats(para);
        let saved = DocumentCore::from_bytes(&serialize_hwp(&model).unwrap()).unwrap();
        let para = &saved.document().sections[0].paragraphs[0];
        assert_eq!(letters(&para.text), "abcdefghijklmnopq", "U+{code:04X}");
        assert_eq!(formats(para), before, "U+{code:04X}");
        assert_eq!(para.char_count as usize, para.text.chars().count() + 17);
    }
}

#[test]
fn blanks_tabs_and_soft_hyphens_stay() {
    let text = "a\tb\nc\u{A0}d\u{2007}e\u{AD}f\u{1E}g\u{1F}h";
    let mut doc = blank();
    doc.insert_text_native(0, 0, 0, text).unwrap();
    assert_eq!(doc.document().sections[0].paragraphs[0].text, text);
    let saved = DocumentCore::from_bytes(&doc.export_hwp_native().unwrap()).unwrap();
    assert_eq!(
        saved.document().sections[0].paragraphs[0].text,
        reopened(text)
    );
}
