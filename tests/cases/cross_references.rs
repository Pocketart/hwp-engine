//! Cross references: the form in the file is the form of Hancom's program, and an update gives each reference the
//! value of its target. The real documents have references that Hancom's program made.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::document_core::hyperlink::HyperlinkTarget;
use rhwp::document_core::queries::{BookmarkHeaderFooter, BookmarkPlace};
use rhwp::document_core::{
    NewReference, ReferenceInfo, ReferenceInserted, ReferenceTarget, ReferenceTargetAddress,
    ReferencesReport,
};
use rhwp::model::control::Control;
use rhwp::model::cross_reference::{ReferenceContent as Content, ReferenceKind as Kind};
use rhwp::wasm_api::HwpDocument;
use std::io::{Cursor, Read};

mod outline_document {
    include!("../common/outline_document.rs");
}
use outline_document::{document, saved, style};

fn open(path: &str) -> HwpDocument {
    HwpDocument::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

fn body(para: usize) -> BookmarkPlace {
    BookmarkPlace {
        section: 0,
        para,
        cell_path: Vec::new(),
        header_footer: None,
    }
}

fn text(doc: &HwpDocument, para: usize) -> &str {
    &doc.document().sections[0].paragraphs[para].text
}

fn para_of(doc: &HwpDocument, start: &str) -> usize {
    let paragraphs = &doc.document().sections[0].paragraphs;
    paragraphs
        .iter()
        .position(|p| p.text.starts_with(start))
        .unwrap()
}

fn target(doc: &HwpDocument, kind: Kind, part: &str) -> ReferenceTarget {
    doc.reference_targets_native()
        .into_iter()
        .find(|target| target.kind == kind && (target.text.contains(part) || target.number == part))
        .unwrap()
}

/// Puts a reference at the end of a paragraph.
fn refer(
    doc: &mut HwpDocument,
    para: usize,
    target: &ReferenceTarget,
    content: Content,
    link: bool,
) -> ReferenceInserted {
    let offset = text(doc, para).chars().count();
    let new = NewReference {
        link,
        ..new_reference(body(para), offset, target, content)
    };
    doc.insert_cross_reference_native(&new).unwrap()
}

fn new_reference(
    place: BookmarkPlace,
    offset: usize,
    target: &ReferenceTarget,
    content: Content,
) -> NewReference {
    NewReference {
        place,
        offset,
        at_caret: false,
        target: ReferenceTargetAddress {
            kind: target.kind,
            place: target.place.clone(),
            control: target.control,
            text: Some(target.text.clone()),
        },
        content,
        link: false,
    }
}

fn update(doc: &mut HwpDocument) -> ReferencesReport {
    doc.update_cross_references_native().unwrap()
}

fn commands(doc: &HwpDocument) -> Vec<(String, u32)> {
    let paragraphs = doc.document().sections[0].paragraphs.iter();
    paragraphs
        .flat_map(|p| &p.controls)
        .filter_map(|control| match control {
            Control::Field(field) if field.command.starts_with('?') => {
                Some((field.command.clone(), field.properties))
            }
            _ => None,
        })
        .collect()
}

fn section_xml(bytes: &[u8]) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    let mut section = archive.by_name("Contents/section0.xml").unwrap();
    section.read_to_string(&mut xml).unwrap();
    xml
}

/// Two headings, a table with a caption, a footnote, an endnote and two bookmarks. The first line is for references.
fn with_all_targets() -> HwpDocument {
    let mut doc = document(&[
        "참조: ",
        "# 첫 장",
        "본문",
        "## 둘째 절",
        "표 앞",
        "끝 문단",
    ]);
    let para = para_of(&doc, "본문");
    doc.insert_footnote_native(0, para, 2).unwrap();
    let last = para_of(&doc, "끝 문단");
    doc.insert_endnote_native(0, last, 1).unwrap();
    doc.add_bookmark_native(0, last, 0, "점:하나").unwrap();
    let para = para_of(&doc, "표 앞");
    doc.create_table_native(0, para, 3, 1, 1).unwrap();
    let paragraphs = &doc.document().sections[0].paragraphs;
    let (para, control) = paragraphs
        .iter()
        .enumerate()
        .find_map(|(para, p)| {
            let mut controls = p.controls.iter();
            let table = controls.position(|control| matches!(control, Control::Table(_)))?;
            Some((para, table))
        })
        .unwrap();
    doc.set_table_properties_native(0, para, control, r#"{"hasCaption":true}"#)
        .unwrap();
    doc
}

#[test]
fn a_new_reference_has_the_form_of_hancom_in_both_formats() {
    let mut doc = with_all_targets();
    let targets = doc.reference_targets_native();
    let names: Vec<(Kind, u8, &str)> = targets
        .iter()
        .map(|target| (target.kind, target.level, target.number.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            (Kind::Heading, 1, "1."),
            (Kind::Heading, 2, "가."),
            (Kind::Table, 0, "1"),
            (Kind::Footnote, 0, "1"),
            (Kind::Bookmark, 0, "점:하나"),
            (Kind::Endnote, 0, "1"),
        ]
    );
    assert!(targets.iter().all(|target| target.page == 1), "{targets:?}");

    let wanted = [
        (Kind::Heading, "첫 장", Content::Page, false, "1"),
        (Kind::Heading, "둘째 절", Content::Number, true, "가."),
        (Kind::Heading, "둘째 절", Content::Text, true, "둘째 절"),
        (Kind::Heading, "둘째 절", Content::Position, false, "아래"),
        (Kind::Table, "1", Content::Number, true, "1"),
        (Kind::Footnote, "1", Content::Number, true, "1"),
        (Kind::Endnote, "1", Content::Number, false, "1"),
        (Kind::Bookmark, "점:하나", Content::Page, true, "1"),
        (Kind::Bookmark, "점:하나", Content::Number, true, "점:하나"),
    ];
    let mut line = "참조:".to_string();
    for (kind, name, content, link, shown) in wanted {
        let end = text(&doc, 0).chars().count();
        doc.insert_text_native(0, 0, end, " ").unwrap();
        let target = target(&doc, kind, name);
        let made = refer(&mut doc, 0, &target, content, link);
        assert!(made.ok, "{made:?}");
        assert_eq!(made.text, shown);
        line += " ";
        line += shown;
    }
    assert_eq!(text(&doc, 0), line);
    let infos = doc.cross_references_native();
    assert_eq!(infos.len(), wanted.len());
    for (info, (kind, _, content, link, shown)) in infos.iter().zip(wanted) {
        assert_eq!(
            (info.kind, info.content, info.link, info.text.as_str()),
            (Some(kind), Some(content), link, shown)
        );
        assert!(info.found);
    }

    let xml = section_xml(&doc.export_hwpx_native().unwrap());
    let ids: Vec<(String, u32)> = commands(&doc);
    assert!(ids.iter().all(|(_, properties)| *properties == 2));
    let command = &ids[0].0;
    let path = &command[..=command.find(';').unwrap()];
    assert_eq!(command, &format!("{path}5;0;0;0;"));
    let id = path.trim_start_matches("?#").trim_end_matches(';');
    assert!(xml.contains(&format!("<hp:p id=\"{id}\"")), "{command}");
    let field = format!(
        "type=\"CROSSREF\" name=\"\" editable=\"0\" dirty=\"0\" fieldid=\"628650598\">\
         <hp:parameters cnt=\"8\" name=\"\"><hp:booleanParam name=\"Fiexde\">1</hp:booleanParam>\
         <hp:integerParam name=\"Prop\">0</hp:integerParam><hp:stringParam name=\"Command\">{command}</hp:stringParam>\
         <hp:stringParam name=\"RefPath\">{path}</hp:stringParam><hp:stringParam name=\"RefType\">TARGET_OUTLINE</hp:stringParam>\
         <hp:stringParam name=\"RefContentType\">OBJECT_TYPE_PAGE</hp:stringParam>\
         <hp:booleanParam name=\"RefHyperLink\">false</hp:booleanParam>\
         <hp:stringParam name=\"RefOpenType\">HWPHYPERLINK_JUMP_CURRENTTAB</hp:stringParam></hp:parameters>"
    );
    let shown = xml.find("CROSSREF").map(|at| &xml[at - 6..at + 700]);
    assert!(xml.contains(&field), "{shown:?}");

    for mut again in saved(&doc) {
        assert_eq!(text(&again, 0), text(&doc, 0));
        assert_eq!(again.cross_references_native(), infos);
        assert_eq!(commands(&again), ids);
        let report = update(&mut again);
        assert_eq!((report.total, report.changed), (wanted.len(), 0));
        assert!(report.unresolved.is_empty());
        // From HWPX to HWP and back.
        for third in saved(&again) {
            assert_eq!(third.cross_references_native(), infos);
            assert_eq!(commands(&third), ids);
        }
    }
}

#[test]
fn an_update_gives_the_new_number_text_page_and_position() {
    let mut doc = document(&["앞", "# 하나", "뒤", "# 둘"]);
    let second = target(&doc, Kind::Heading, "둘");
    let mut show = |para: usize, content| refer(&mut doc, para, &second, content, false).text;
    assert_eq!(show(0, Content::Number), "2.");
    assert_eq!(show(0, Content::Page), "1");
    assert_eq!(show(2, Content::Text), "둘");
    assert_eq!(show(2, Content::Position), "아래");
    assert_eq!(text(&doc, 0), "앞2.1");

    // One more heading before the target, another text, another page, and the reference is now after it.
    doc.split_paragraph_native(0, 1, 2, None).unwrap();
    doc.insert_text_native(0, 2, 0, "새 장").unwrap();
    let para = para_of(&doc, "둘");
    doc.insert_text_native(0, para, 1, "째").unwrap();
    let para = para_of(&doc, "뒤");
    doc.insert_page_break_native(0, para, 0).unwrap();
    let report = update(&mut doc);
    assert_eq!((report.total, report.changed), (4, 3), "{report:?}");
    assert_eq!(text(&doc, 0), "앞3.2");
    assert_eq!(text(&doc, para_of(&doc, "뒤")), "뒤둘째아래");
    assert_eq!(update(&mut doc).changed, 0);
    for again in saved(&doc) {
        assert_eq!(text(&again, 0), "앞3.2");
        assert_eq!(
            again.cross_references_native(),
            doc.cross_references_native()
        );
    }

    // Without its target, a reference keeps its text.
    let (para, plain) = (para_of(&doc, "둘째"), style(&doc, "바탕글"));
    doc.apply_style_native(0, para, plain).unwrap();
    let report = update(&mut doc);
    assert_eq!(report.unresolved.len(), 1, "a paragraph without a number");
    doc.delete_text_native(0, para, 0, 2).unwrap();
    doc.merge_paragraph_native(0, para).unwrap();
    let report = update(&mut doc);
    assert_eq!((report.changed, report.unresolved.len()), (0, 4));
    assert!(report.unresolved.iter().all(|reference| !reference.found));
    assert_eq!(text(&doc, 0), "앞3.2");
}

#[test]
fn text_beside_a_reference_stays_after_an_update() {
    let mut doc = document(&["쪽", "# 하나"]);
    let heading = target(&doc, Kind::Heading, "하나");
    let made = refer(&mut doc, 0, &heading, Content::Page, false);
    assert_eq!((made.start, made.end), (1, 2));
    doc.insert_text_native(0, 0, 2, "쪽 참조").unwrap();
    doc.insert_text_native(0, 0, 1, " 약 ").unwrap();
    doc.insert_page_break_native(0, 1, 0).unwrap();
    assert_eq!(update(&mut doc).changed, 1);
    assert_eq!(text(&doc, 0), "쪽 약 2쪽 참조");
    let info = &doc.cross_references_native()[0];
    assert_eq!((info.start, info.end), (4, 5));

    // A reference has no place inside another field.
    let heading = target(&doc, Kind::Heading, "하나");
    let long = refer(&mut doc, 0, &heading, Content::Text, false);
    let mut insert = |offset, target: &ReferenceTarget| {
        let new = new_reference(body(0), offset, target, Content::Page);
        doc.insert_cross_reference_native(&new).unwrap().reason
    };
    assert_eq!(insert(long.start + 1, &heading), Some("insideField"));
    let missing = ReferenceTarget {
        place: body(0),
        ..heading.clone()
    };
    assert_eq!(insert(0, &missing), Some("noTarget"));
    let after = doc.cross_references_native().len();
    assert_eq!(after, 2);
}

/// The caret of the editor also counts the marks of the notes.
#[test]
fn a_reference_at_the_caret_keeps_its_side_of_a_note() {
    let mut doc = document(&["가나", "# 하나"]);
    doc.insert_footnote_native(0, 0, 1).unwrap();
    doc.insert_footnote_native(0, 0, 2).unwrap();
    let heading = target(&doc, Kind::Heading, "하나");
    // The carets are after the last mark, and before and after the first one.
    for caret in [4, 2, 1] {
        let new = NewReference {
            at_caret: true,
            ..new_reference(body(0), caret, &heading, Content::Page)
        };
        assert!(doc.insert_cross_reference_native(&new).unwrap().ok);
    }
    let order = |doc: &HwpDocument| -> Vec<String> {
        let p = &doc.document().sections[0].paragraphs[0];
        let positions = p.control_text_positions();
        let controls = p.controls.iter().zip(positions);
        controls
            .filter_map(|(control, at)| match control {
                Control::Footnote(_) => Some(format!("note {at}")),
                Control::Field(_) => Some(format!("reference {at}")),
                _ => None,
            })
            .collect()
    };
    let wanted = [
        "reference 1",
        "note 2",
        "reference 2",
        "note 4",
        "reference 4",
    ];
    assert_eq!(text(&doc, 0), "가11나1");
    assert_eq!(order(&doc), wanted);
    for mut again in saved(&doc) {
        assert_eq!(order(&again), wanted);
        assert_eq!(update(&mut again).changed, 0);
        assert_eq!(shown(&again.cross_references_native()), ["1", "1", "1"]);
    }

    // A bookmark around the text does not refuse a reference.
    let mut doc = document(&["가나다", "# 하나"]);
    doc.add_block_bookmark_native(&body(0), 0, 0, 3, "덩이")
        .unwrap();
    let new = new_reference(body(0), 1, &heading, Content::Page);
    assert!(doc.insert_cross_reference_native(&new).unwrap().ok);
    let block = target(&doc, Kind::Bookmark, "덩이");
    assert_eq!(block.text, "가1나다");
    for again in saved(&doc) {
        assert_eq!(target(&again, Kind::Bookmark, "덩이").text, "가1나다");
        assert_eq!(
            again.cross_references_native(),
            doc.cross_references_native()
        );
    }
}

#[test]
fn a_linked_reference_gives_its_characters_and_its_command() {
    let mut doc = document(&["# First", "# Second", "See"]);
    let second = target(&doc, Kind::Heading, "Second");
    let linked = refer(&mut doc, 2, &second, Content::Text, true);
    let plain = refer(&mut doc, 2, &second, Content::Number, false);
    assert!(linked.ok && plain.ok);
    let links = doc.linked_references_native(&HyperlinkTarget::body(0, 2));
    let [link] = &links.unwrap()[..] else {
        panic!("only one reference is a link");
    };
    let found = (link.field_id, link.start, link.end, link.text.as_str());
    assert_eq!(found, (linked.field_id, linked.start, linked.end, "Second"));
    assert_eq!(doc.reference_place_native(&link.uri).unwrap().place.para, 1);
    // A dialog for links does not get the reference.
    let other = doc.hyperlinks_native(&HyperlinkTarget::body(0, 2));
    assert!(other.unwrap().is_empty());
}

#[test]
fn a_reference_without_its_text_takes_no_new_text() {
    for after in ["", " too"] {
        let mut doc = document(&["# First", "See:"]);
        let first = target(&doc, Kind::Heading, "First");
        let made = refer(&mut doc, 1, &first, Content::Text, true);
        doc.insert_text_native(0, 1, made.end, after).unwrap();
        let place = HyperlinkTarget::body(0, 1);
        let codes = |doc: &HwpDocument| doc.code_ranges_native(&place).unwrap();
        assert_eq!(codes(&doc), [(made.start, made.end)]);
        doc.delete_text_native(0, 1, made.start, 5).unwrap();
        for (index, letter) in ["a", "b"].into_iter().enumerate() {
            let at = made.start + index;
            doc.insert_text_native(0, 1, at, letter).unwrap();
        }
        for mut doc in saved(&doc).into_iter().chain([doc]) {
            assert!(doc.cross_references_native().is_empty());
            assert_eq!(update(&mut doc).total, 0);
            assert_eq!(text(&doc, 1), format!("See:ab{after}"));
            let [(start, end)] = codes(&doc)[..] else {
                panic!("the file keeps the empty field");
            };
            assert_eq!(start, end);
        }
    }
}

#[test]
fn a_reference_works_in_a_cell_and_in_a_note() {
    let mut doc = with_all_targets();
    let all = doc.reference_targets_native();
    let table = target(&doc, Kind::Table, "1");
    let note = target(&doc, Kind::Footnote, "1");
    let inside = |target: &ReferenceTarget| BookmarkPlace {
        cell_path: vec![(target.control.unwrap(), 0, 0)],
        ..target.place.clone()
    };
    let heading = &all[1];
    for place in [inside(&table), inside(&note)] {
        let new = new_reference(place, 0, heading, Content::Number);
        let made = doc.insert_cross_reference_native(&new).unwrap();
        assert_eq!((made.ok, made.text.as_str()), (true, "가."));
    }
    let first = para_of(&doc, "첫 장");
    let second = style(&doc, "개요 2");
    doc.split_paragraph_native(0, first, 3, None).unwrap();
    doc.insert_text_native(0, first + 1, 0, "새 절").unwrap();
    doc.apply_style_native(0, first + 1, second).unwrap();
    assert_eq!(update(&mut doc).changed, 2);
    for again in saved(&doc) {
        let infos = again.cross_references_native();
        assert_eq!(infos, doc.cross_references_native());
        assert!(infos.iter().all(|info| info.text == "나." && info.found));
    }
}

#[test]
fn a_reference_works_in_a_header() {
    let mut doc = document(&["본문", "# 하나"]);
    doc.create_header_footer_native(0, true, 0).unwrap();
    doc.insert_text_in_header_footer_native(0, true, 0, 0, 0, "장: ")
        .unwrap();
    let heading = target(&doc, Kind::Heading, "하나");
    let place = BookmarkPlace {
        header_footer: Some(BookmarkHeaderFooter {
            is_header: true,
            apply_to: 0,
        }),
        ..body(0)
    };
    let new = new_reference(place, 3, &heading, Content::Text);
    assert!(doc.insert_cross_reference_native(&new).unwrap().ok);
    doc.insert_text_native(0, 1, 2, " 둘").unwrap();
    assert_eq!(update(&mut doc).changed, 1);
    let page = doc.render_page_svg_native(0).unwrap();
    let letters = page.matches(">둘<").count();
    assert_eq!(letters, 2, "the header and the heading");
    for again in saved(&doc) {
        let infos = again.cross_references_native();
        assert_eq!(infos, doc.cross_references_native());
        assert_eq!(shown(&infos), ["하나 둘"]);
    }
}

#[test]
fn a_link_gives_the_place_of_its_target() {
    let mut doc = with_all_targets();
    let heading = target(&doc, Kind::Heading, "둘째 절");
    refer(&mut doc, 0, &heading, Content::Page, true);
    let table = target(&doc, Kind::Table, "1");
    refer(&mut doc, 0, &table, Content::Page, true);
    let ids: Vec<String> = commands(&doc)
        .iter()
        .map(|(command, _)| command[..command.find(';').unwrap()].to_string())
        .collect();
    for command in [
        ids[0].clone(),
        format!("{};0;1;0;", ids[0]),
        format!("{};5;0;1;0;", ids[0]),
    ] {
        let found = doc.reference_place_native(&command).unwrap();
        assert_eq!((found.place, found.control), (heading.place.clone(), None));
    }
    for command in [
        ids[1].clone(),
        format!("{};0;2;0;", ids[1]),
        format!("{};0;1;1;0;", ids[1]),
    ] {
        let found = doc.reference_place_native(&command).unwrap();
        assert_eq!(
            (found.place, found.control),
            (table.place.clone(), table.control)
        );
    }
    let bookmark = target(&doc, Kind::Bookmark, "점:하나");
    for command in ["?점\\:하나;0;0;0;", "?점\\:하나;6;0;1;0;"] {
        let found = doc.reference_place_native(command).unwrap();
        assert_eq!((&found.place, found.page), (&bookmark.place, 1));
    }
    for other in ["?#999", "?없음;0;0;0;", "https\\://example.com;1;0;0;", ""] {
        assert_eq!(doc.reference_place_native(other), None, "{other}");
    }
}

#[test]
fn a_heading_keeps_its_references_after_a_return_before_it() {
    let mut doc = document(&["쪽", "# 하나", "본문"]);
    let heading = target(&doc, Kind::Heading, "하나");
    refer(&mut doc, 0, &heading, Content::Text, false);
    let number =
        |doc: &HwpDocument, para: usize| doc.document().sections[0].paragraphs[para].instance_id();
    let own = number(&doc, 1);
    assert!(own.is_some());
    doc.split_paragraph_native(0, 1, 0, None).unwrap();
    assert_eq!((number(&doc, 1), number(&doc, 2)), (None, own));
    assert_eq!(update(&mut doc).unresolved, []);
    assert_eq!(text(&doc, 0), "쪽하나");
    // An undo joins the two paragraphs.
    doc.merge_paragraph_native(0, 2).unwrap();
    assert_eq!((number(&doc, 1), number(&doc, 2)), (own, None));

    // A Backspace before the heading, and its undo with the saved values.
    doc.split_paragraph_native(0, 1, 0, None).unwrap();
    let joined = doc.merge_paragraph_native(0, 2).unwrap();
    let joined: serde_json::Value = serde_json::from_str(&joined).unwrap();
    let meta = serde_json::from_value(joined["removedParaMeta"].clone()).unwrap();
    doc.split_paragraph_native(0, 1, 0, Some(meta)).unwrap();
    assert_eq!((number(&doc, 1), number(&doc, 2)), (None, own));

    doc.insert_page_break_native(0, 2, 0).unwrap();
    assert_eq!(number(&doc, 3), own);
    assert_eq!(update(&mut doc).unresolved, []);
    for again in saved(&doc) {
        assert!(again.cross_references_native()[0].found);
    }
}

/// Another person puts a paragraph in after the editor read the places.
#[test]
fn an_edit_before_the_place_loses_no_text() {
    let mut doc = document(&["# 하나", "# 둘", "참조"]);
    let texts = |doc: &HwpDocument| -> Vec<String> {
        let paragraphs = &doc.document().sections[0].paragraphs;
        paragraphs.iter().map(|p| p.text.clone()).collect()
    };
    let old = target(&doc, Kind::Heading, "둘");
    refer(&mut doc, 2, &old, Content::Text, false);
    doc.split_paragraph_native(0, 0, 0, None).unwrap();
    let before = texts(&doc);
    assert_eq!(before, ["", "하나", "둘", "참조둘"]);

    // The first heading is now at the place of the second one.
    let new = new_reference(body(3), 0, &old, Content::Text);
    let made = doc.insert_cross_reference_native(&new).unwrap();
    assert_eq!((made.ok, made.reason), (false, Some("noTarget")));
    // The paragraph with this number is now a shorter one, and after the last one there is none.
    let now = target(&doc, Kind::Heading, "둘");
    for para in [2, 4] {
        let new = new_reference(body(para), 3, &now, Content::Text);
        assert!(doc.insert_cross_reference_native(&new).is_err());
    }
    assert_eq!(texts(&doc), before);

    doc.insert_text_native(0, 2, 1, "째").unwrap();
    let report = update(&mut doc);
    assert_eq!((report.changed, report.unresolved.len()), (1, 0));
    assert_eq!(texts(&doc), ["", "하나", "둘째", "참조둘째"]);
}

fn shown(infos: &[ReferenceInfo]) -> Vec<String> {
    infos.iter().map(|info| info.text.clone()).collect()
}

/// Hancom's program calculated the texts of these references, so an update must not change them. The last number counts
/// the references to a table or a picture that the document does not have.
#[test]
fn an_update_of_real_documents_gives_the_values_of_hancom() {
    for (path, total, unresolved) in [
        (
            "mydocs/pr/assets/issue_7633_8334/followup8438/book-reference/hwpspec-book-saved.hwpx",
            142,
            5,
        ),
        ("samples/pic-in-head-01.hwp", 13, 1),
        (
            "samples/issue6284/child_policy_top_caption_charts.hwpx",
            6,
            0,
        ),
        (
            "samples/issue10204/special_education_statistics_guide_2026.hwpx",
            13,
            0,
        ),
        ("samples/hwpctl_ParameterSetID_Item_v1.2.hwp", 3, 0),
        (
            "samples/issue5941/1490000-201600081_roadmap_research.hwp",
            18,
            18,
        ),
    ] {
        let mut doc = open(path);
        let before = shown(&doc.cross_references_native());
        assert_eq!(before.len(), total, "{path}");
        let report = update(&mut doc);
        let after = shown(&doc.cross_references_native());
        assert_eq!(after, before, "{path}");
        assert_eq!(
            report.unresolved.len(),
            unresolved,
            "{path} {:?}",
            report.unresolved
        );
    }
}
