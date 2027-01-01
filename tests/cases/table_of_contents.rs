//! The table of contents: the form in the file is the form of Hancom's program, and an update keeps the work of the
//! author. The document `07612.hwp` has a table of contents that Hancom's program made.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::document_core::{ContentsOptions, ContentsReport};
use rhwp::model::control::Control;
use rhwp::wasm_api::HwpDocument;
use std::io::{Cursor, Read};

const REAL: &str = "mydocs/pr/assets/planet6897_20261203/inputs/07612.hwp";

/// One paragraph for each line. `#` gives the first outline level, `##` the second.
fn document(lines: &[&str]) -> HwpDocument {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    let mut end = 0;
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            doc.split_paragraph_native(0, index - 1, end, None).unwrap();
        }
        let level = line.chars().take_while(|ch| *ch == '#').count();
        let text = line[level..].trim();
        end = text.chars().count();
        if !text.is_empty() {
            doc.insert_text_native(0, index, 0, text).unwrap();
        }
        let name = match level {
            0 => "바탕글".to_string(),
            level => format!("개요 {level}"),
        };
        let style = style(&doc, &name);
        doc.apply_style_native(0, index, style).unwrap();
    }
    doc
}

fn style(doc: &HwpDocument, name: &str) -> usize {
    doc.document()
        .doc_info
        .styles
        .iter()
        .position(|style| style.local_name == name)
        .unwrap()
}

fn texts(doc: &HwpDocument) -> Vec<String> {
    doc.document().sections[0]
        .paragraphs
        .iter()
        .map(|paragraph| paragraph.text.clone())
        .collect()
}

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

fn update(doc: &mut HwpDocument) -> ContentsReport {
    let id = doc.tables_of_contents_native()[0].field_id;
    doc.update_table_of_contents_native(id).unwrap()
}

/// The text between two marks.
fn part<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let from = text.find(start).unwrap() + start.len();
    &text[from..from + text[from..].find(end).unwrap()]
}

/// The document after a save in each format.
fn saved(doc: &HwpDocument) -> [HwpDocument; 2] {
    [
        doc.export_hwpx_native().unwrap(),
        doc.export_hwp_native().unwrap(),
    ]
    .map(|bytes| HwpDocument::from_bytes(&bytes).unwrap())
}

#[test]
fn a_new_table_of_contents_has_the_form_of_hancom() {
    let mut doc = document(&["# 첫 장", "본문", "## 둘째 절", "본문", "# 끝 장"]);
    let made = doc
        .create_table_of_contents_native(0, 0, 0, &ContentsOptions::default())
        .unwrap();
    assert!(made.ok);
    assert_eq!((made.para, made.end_para, made.entries), (0, 4, 3));
    assert_eq!(
        texts(&doc)[..6],
        [
            "<제목 차례>",
            "1. 첫 장\t1",
            "가. 둘째 절\t1",
            "2. 끝 장\t1",
            "",
            "첫 장"
        ]
    );
    let names: Vec<&str> = doc.document().sections[0].paragraphs[..6]
        .iter()
        .map(|p| {
            doc.document().doc_info.styles[p.style_id as usize]
                .local_name
                .as_str()
        })
        .collect();
    assert_eq!(
        names,
        [
            "차례 제목",
            "차례 1",
            "차례 2",
            "차례 1",
            "바탕글",
            "개요 1"
        ]
    );

    let xml = section_xml(&doc.export_hwpx_native().unwrap());
    let field = part(&xml, "<hp:fieldBegin id=\"1\" ", "</hp:fieldBegin>");
    assert!(field.starts_with("type=\"TABLEOFCONTENTS\" name=\"\" editable=\"1\" dirty=\"0\""));
    assert!(field.contains("fieldid=\"628387683\""));
    assert!(field.contains(
        "<hp:parameters cnt=\"2\" name=\"\"><hp:integerParam name=\"Prop\">8</hp:integerParam>\
         <hp:stringParam name=\"Command\" xml:space=\"preserve\">TableOfContents:set:140:ContentsMake:uint:17 \
         ContentsStyles:wstring:0: ContentsLevel:int:2 ContentsAutoTabRight:int:0 ContentsLeader:int:3 \
         ContentsHyperlink:bool:1  </hp:stringParam></hp:parameters>"
    ));
    assert!(xml.contains("<hp:fieldEnd beginIDRef=\"1\" fieldid=\"628387683\"/>"));

    // Each line is a link to the paragraph of its heading.
    let link = part(&xml, "<hp:fieldBegin id=\"2\" ", "</hp:fieldBegin>");
    assert!(link.starts_with("type=\"HYPERLINK\" name=\"\" editable=\"0\" dirty=\"1\""));
    let id = part(link, "name=\"Command\">?#", ";0;1;0;<");
    assert!(link.contains("HWPHYPERLINK_TARGET_OUTLINE"));
    let heading = part(&xml, &format!("<hp:p id=\"{id}\""), "</hp:p>");
    assert!(heading.contains("<hp:t>첫 장</hp:t>"));

    // The page number is at the right edge after a dashed line.
    let shape = doc.document().sections[0].paragraphs[1].para_shape_id as usize;
    let tab = doc.document().doc_info.para_shapes[shape].tab_def_id as usize;
    let tab = &doc.document().doc_info.tab_defs[tab];
    assert_eq!(tab.tabs.len(), 1);
    assert_eq!((tab.tabs[0].tab_type, tab.tabs[0].fill_type), (1, 3));
}

#[test]
fn both_formats_keep_a_new_table_of_contents() {
    let mut doc = document(&["# 첫 장", "본문", "## 둘째 절", "본문", "# 끝 장"]);
    doc.create_table_of_contents_native(0, 0, 0, &ContentsOptions::default())
        .unwrap();
    for mut again in saved(&doc) {
        assert_eq!(texts(&again), texts(&doc));
        assert_eq!(
            again.tables_of_contents_native(),
            doc.tables_of_contents_native()
        );
        assert!(without_heights(&again) == without_heights(&doc));
        let report = update(&mut again);
        assert_eq!((report.entries, report.changed), (3, 0));
        assert!(report.added.is_empty() && report.removed.is_empty());
        // A second save has the same field and the same links.
        for third in saved(&again) {
            assert_eq!(links(&third), links(&doc));
        }
    }
}

/// The letters and the leader lines of the first page. The lines of new paragraphs have no saved height.
fn without_heights(doc: &HwpDocument) -> Vec<String> {
    let page = doc.render_page_svg_native(0).unwrap();
    let marks = page
        .lines()
        .filter(|line| line.contains("<text") || line.contains("<circle"));
    marks
        .map(|line| {
            let parts = line.split(' ');
            let kept = parts.filter(|part| !part.starts_with("y=") && !part.starts_with("cy="));
            kept.collect::<Vec<_>>().join(" ")
        })
        .collect()
}

/// The command of each link and the text of the paragraph that it names.
fn links(doc: &HwpDocument) -> Vec<(String, String)> {
    let paragraphs = &doc.document().sections[0].paragraphs;
    let named = |id: &str| {
        paragraphs
            .iter()
            .find(|p| p.instance_id().is_some_and(|own| own.to_string() == id))
            .map(|p| p.text.clone())
            .unwrap()
    };
    paragraphs
        .iter()
        .flat_map(|p| &p.controls)
        .filter_map(|control| match control {
            Control::Field(field) => {
                let id = field.command.strip_prefix("?#")?.split(';').next()?;
                Some((field.command.clone(), named(id)))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn an_update_follows_the_headings_and_keeps_the_format() {
    let mut doc = document(&["# 하나", "본문", "# 둘", "본문", "# 셋", "본문"]);
    doc.create_table_of_contents_native(0, 0, 0, &ContentsOptions::default())
        .unwrap();
    // The author gives a line its own format and adds a remark.
    let bold = r#"{"bold":true}"#;
    doc.apply_char_format_native(0, 2, 0, 5, bold).unwrap();
    let own = doc.document().sections[0].paragraphs[2].char_shapes.clone();
    let end = texts(&doc)[3].chars().count();
    doc.split_paragraph_native(0, 3, end, None).unwrap();
    doc.insert_text_native(0, 4, 0, "저자의 말").unwrap();

    // 0 title, 1..=3 lines, 4 remark, 5 end, 6 하나, 8 둘, 10 셋
    assert_eq!(texts(&doc)[6], "하나");
    doc.insert_text_native(0, 8, 1, " 새 이름").unwrap();
    doc.insert_page_break_native(0, 9, 2).unwrap();
    let report = update(&mut doc);
    assert_eq!(
        texts(&doc)[..6],
        [
            "<제목 차례>",
            "1. 하나\t1",
            "2. 둘 새 이름\t1",
            "3. 셋\t2",
            "저자의 말",
            ""
        ]
    );
    assert_eq!((report.entries, report.changed), (3, 2));
    assert!(report.added.is_empty() && report.removed.is_empty());
    let shapes = &doc.document().sections[0].paragraphs[2].char_shapes;
    assert_eq!(shapes[1].char_shape_id, own[1].char_shape_id);

    // A heading goes away and another one is new.
    let second = style(&doc, "개요 2");
    doc.apply_style_native(0, 6, 0).unwrap();
    doc.apply_style_native(0, 7, second).unwrap();
    let report = update(&mut doc);
    assert_eq!(
        texts(&doc)[..6],
        [
            "<제목 차례>",
            "가. 본문\t1",
            "1. 둘 새 이름\t1",
            "2. 셋\t2",
            "저자의 말",
            ""
        ]
    );
    assert_eq!(report.removed, ["1. 하나"]);
    assert_eq!(report.added, ["가. 본문"]);
    for again in saved(&doc) {
        assert_eq!(texts(&again), texts(&doc));
        assert_eq!(links(&again), links(&doc));
    }
}

#[test]
fn the_page_numbers_are_correct_after_the_contents_move_the_pages() {
    let mut doc = document(&["# 장"; 60]);
    let last = |doc: &HwpDocument| {
        let end = doc.document().sections[0].paragraphs.len() - 1;
        let page = doc.get_page_of_position_native(0, end).unwrap();
        let page: serde_json::Value = serde_json::from_str(&page).unwrap();
        page["page"].as_u64().unwrap() + 1
    };
    let before = last(&doc);
    let made = doc
        .create_table_of_contents_native(0, 0, 0, &ContentsOptions::default())
        .unwrap();
    let after = last(&doc);
    assert!(after >= before + 2, "{before} {after}");
    assert_eq!(made.entries, 60);
    assert_eq!(texts(&doc)[60], format!("60. 장\t{after}"));
    assert_eq!(update(&mut doc).changed, 0);
}

#[test]
fn a_place_in_a_paragraph_divides_it_and_no_heading_changes_nothing() {
    let mut doc = document(&["앞 뒤", "# 장"]);
    doc.create_table_of_contents_native(0, 0, 2, &ContentsOptions::default())
        .unwrap();
    assert_eq!(
        texts(&doc),
        ["앞 ", "<제목 차례>", "1. 장\t1", "", "뒤", "장"]
    );
    let inside = doc
        .create_table_of_contents_native(0, 2, 1, &ContentsOptions::default())
        .unwrap();
    assert_eq!((inside.ok, inside.reason), (false, Some("insideField")));

    let mut doc = document(&["본문"]);
    let made = doc
        .create_table_of_contents_native(0, 0, 0, &ContentsOptions::default())
        .unwrap();
    assert_eq!((made.ok, made.reason), (false, Some("noTargets")));
    assert_eq!(texts(&doc), ["본문"]);
}

#[test]
fn styles_and_captions_make_lines_too() {
    let mut doc = document(&["머리", "# 장"]);
    let body = style(&doc, "본문");
    doc.apply_style_native(0, 0, body).unwrap();
    let options = ContentsOptions {
        styles: vec!["본문".into()],
        ..ContentsOptions::default()
    };
    doc.create_table_of_contents_native(0, 1, 0, &options)
        .unwrap();
    assert_eq!(
        texts(&doc)[1..5],
        ["<제목 차례>", "머리\t1", "1. 장\t1", ""]
    );
    let info = &doc.tables_of_contents_native()[0];
    assert_eq!(info.styles, ["개요 1", "개요 2", "개요 3", "본문"]);
    // Hancom's program makes no link to a heading without an outline level.
    assert!(info.links);
    let named: Vec<String> = links(&doc).into_iter().map(|(_, text)| text).collect();
    assert_eq!(named, ["장"]);

    let mut doc = HwpDocument::from_bytes(&std::fs::read(REAL).unwrap()).unwrap();
    let options = ContentsOptions {
        headings: false,
        tables: true,
        pictures: true,
        equations: true,
        ..ContentsOptions::default()
    };
    let made = doc
        .create_table_of_contents_native(0, 0, 0, &options)
        .unwrap();
    let all = texts(&doc)[..made.end_para + 1].join("\n");
    assert!(all.starts_with("<표 차례>\n"), "{all}");
    assert!(
        all.contains("\n<표 1> 독일의 코로나19 극복지원\t11\n"),
        "{all}"
    );
    assert!(all.contains("\n\n<그림 차례>\n<그림 1> 소상공인"), "{all}");
    assert!(all.ends_with("\n\n<수식 차례>\n"), "{all}");
    for again in saved(&doc) {
        assert_eq!(
            again.tables_of_contents_native(),
            doc.tables_of_contents_native()
        );
        assert_eq!(texts(&again)[..made.end_para + 1].join("\n"), all);
    }
}

#[test]
fn an_update_of_a_real_document_changes_only_what_is_different() {
    let mut doc = HwpDocument::from_bytes(&std::fs::read(REAL).unwrap()).unwrap();
    let info = doc.tables_of_contents_native().remove(0);
    assert!(info.can_update);
    assert_eq!(info.styles, ["장", "절", "1", "1)"]);
    let start = info.place.para;
    let before = texts(&doc)[start..=info.end_para].to_vec();
    let shape = |doc: &HwpDocument, para: usize| {
        let p = &doc.document().sections[0].paragraphs[para];
        (p.para_shape_id, p.style_id, p.char_shapes[0].char_shape_id)
    };
    let shapes: Vec<_> = (start..=info.end_para)
        .map(|para| shape(&doc, para))
        .collect();
    let report = update(&mut doc);
    let after = texts(&doc)[start..=report.end_para].to_vec();
    assert_eq!(report.para, start);
    // The author removed the lines of the summary before the table of contents.
    assert!(report.skipped.contains(&"<연구 요약>".to_string()));
    assert!(report.removed.is_empty());
    // The pages of Hancom's program and the format of the author, except for one line.
    let page = |line: &String| line.rsplit('\t').next().unwrap().to_string();
    let mut other = 0;
    let mut at = 0;
    for (index, line) in before.iter().enumerate() {
        let number = line.split_whitespace().next().unwrap_or("");
        while !after[at].trim_start().starts_with(number) || after[at].is_empty() != line.is_empty()
        {
            at += 1;
        }
        other += usize::from(page(&after[at]) != page(line));
        assert_eq!(shape(&doc, start + at), shapes[index], "{line}");
        at += 1;
    }
    assert!(other <= 1, "{other} other pages");
    for again in saved(&doc) {
        assert_eq!(texts(&again), texts(&doc));
        assert_eq!(
            again.tables_of_contents_native(),
            doc.tables_of_contents_native()
        );
    }
}

#[test]
fn the_field_keeps_its_end_when_the_last_line_goes_away() {
    let mut doc = document(&["# 하나", "# 둘"]);
    let options = ContentsOptions {
        titles: false,
        tables: true,
        ..ContentsOptions::default()
    };
    doc.create_table_of_contents_native(0, 0, 0, &options)
        .unwrap();
    assert_eq!(texts(&doc), ["1. 하나\t1", "2. 둘\t1", "", "하나", "둘"]);
    // Some authors remove the blank line, so the end of the field is after the last page number.
    doc.merge_paragraph_native(0, 2).unwrap();
    assert_eq!(texts(&doc)[..3], ["1. 하나\t1", "2. 둘\t1", "하나"]);
    doc.apply_style_native(0, 3, 0).unwrap();
    let report = update(&mut doc);
    assert_eq!(report.removed, ["2. 둘"]);
    assert_eq!(texts(&doc), ["1. 하나\t1", "", "하나", "둘"]);

    let first = style(&doc, "개요 1");
    doc.apply_style_native(0, 3, first).unwrap();
    doc.merge_paragraph_native(0, 1).unwrap();
    let info = &doc.tables_of_contents_native()[0];
    assert!(!info.can_update, "one paragraph has the complete field");
    for again in saved(&doc) {
        assert_eq!(texts(&again), texts(&doc));
        assert_eq!(links(&again), links(&doc));
    }
}

#[test]
fn a_table_of_contents_in_a_cell_is_updated_too() {
    let mut doc = document(&["표", "# 하나", "본문", "# 둘"]);
    let made = doc
        .create_table_of_contents_native(0, 2, 0, &ContentsOptions::default())
        .unwrap();
    assert_eq!((made.para, made.end_para), (2, 5));
    doc.create_table_native(0, 0, 1, 1, 1).unwrap();
    let place = doc.document().sections[0]
        .paragraphs
        .iter()
        .enumerate()
        .find_map(|(para, p)| {
            let table = p
                .controls
                .iter()
                .position(|c| matches!(c, Control::Table(_)))?;
            Some((para, table))
        })
        .unwrap();
    // Some authors put the table of contents in a frame.
    let mut whole = doc.document().clone();
    let list = &mut whole.sections[0].paragraphs;
    let start = list.iter().position(|p| p.text == "<제목 차례>").unwrap();
    let lines: Vec<_> = list.drain(start..start + 4).collect();
    let Control::Table(table) = &mut list[place.0].controls[place.1] else {
        unreachable!()
    };
    table.cells[0].paragraphs = lines;
    whole.sections[0].raw_stream = None;
    doc.set_document(whole);

    let info = doc.tables_of_contents_native().remove(0);
    assert_eq!(info.place.cell_path, [(place.1, 0, 0)]);
    assert_eq!(info.end_para, 3);
    let last = doc.document().sections[0].paragraphs.len() - 1;
    doc.insert_text_native(0, last, 1, " 번째").unwrap();
    doc.split_paragraph_native(0, last, 4, None).unwrap();
    doc.insert_text_native(0, last + 1, 0, "셋").unwrap();
    let report = update(&mut doc);
    assert_eq!(report.added, ["3. 셋"]);
    let cell = |doc: &HwpDocument| -> Vec<String> {
        let Control::Table(table) =
            &doc.document().sections[0].paragraphs[place.0].controls[place.1]
        else {
            unreachable!()
        };
        table.cells[0]
            .paragraphs
            .iter()
            .map(|p| p.text.clone())
            .collect()
    };
    let lines = ["<제목 차례>", "1. 하나\t1", "2. 둘 번째\t1", "3. 셋\t1", ""];
    assert_eq!(cell(&doc), lines);
    for again in saved(&doc) {
        assert_eq!(cell(&again), lines);
    }
}

/// Another person puts a paragraph in after the editor read the places.
#[test]
fn an_edit_before_the_place_loses_no_text() {
    let mut doc = document(&[
        "머리글",
        "# 첫 장",
        "본문",
        "# 끝 장",
        "긴 글의 마지막 문단",
    ]);
    let (para, offset) = (4, 6);
    doc.split_paragraph_native(0, 0, 0, None).unwrap();
    let before = texts(&doc);
    // The paragraph with this number is now a shorter one, and after the last one there is none.
    for para in [para, before.len()] {
        let options = ContentsOptions::default();
        let made = doc.create_table_of_contents_native(0, para, offset, &options);
        assert!(made.is_err(), "{made:?}");
        assert_eq!(texts(&doc), before);
    }

    let made = doc
        .create_table_of_contents_native(0, 1, 0, &ContentsOptions::default())
        .unwrap();
    let info = doc.tables_of_contents_native().remove(0);
    doc.split_paragraph_native(0, 0, 0, None).unwrap();
    doc.insert_text_native(0, 0, 0, "새 문단").unwrap();
    doc.insert_text_native(0, made.end_para + 3, 0, "새 ")
        .unwrap();
    let mut wanted = texts(&doc);
    let report = doc.update_table_of_contents_native(info.field_id).unwrap();
    assert!(report.ok && report.changed == 1, "{report:?}");
    assert_eq!(report.para, info.place.para + 1);
    wanted[report.para + 1] = "1. 새 첫 장\t1".to_string();
    assert_eq!(texts(&doc), wanted);

    // The table of contents is gone.
    for _ in report.para..=report.end_para {
        doc.delete_paragraph_native(0, report.para).unwrap();
    }
    let before = texts(&doc);
    let report = doc.update_table_of_contents_native(info.field_id).unwrap();
    assert_eq!((report.ok, report.reason), (false, Some("notFound")));
    assert_eq!(texts(&doc), before);
}
