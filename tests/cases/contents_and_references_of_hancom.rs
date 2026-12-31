//! Hancom's program (HWP for Mac 12.30.0) made the documents of `samples/contents_and_references`, with a table of
//! contents from its own dialog. This engine reads the same values and writes the same form.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::document_core::{ContentsOptions, NewReference, ReferenceInfo, ReferenceTargetAddress};
use rhwp::model::control::Control;
use rhwp::model::cross_reference::ReferenceKind;
use rhwp::model::paragraph::{CharShapeRef, Paragraph};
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

/// Hancom's own tables of contents: all lists, headings of an outline level and of a style, and an automatic tab.
const CONTENTS: [&str; 4] = [
    HWPX,
    HWP,
    "samples/contents_and_references/hancom-mac-styles.hwpx",
    "samples/contents_and_references/hancom-mac-automatic-tab.hwpx",
];

fn texts(doc: &HwpDocument) -> Vec<&str> {
    paragraphs(doc).iter().map(|p| p.text.as_str()).collect()
}

/// The options of the dialog that made this table of contents.
fn options(doc: &HwpDocument) -> ContentsOptions {
    let info = &doc.tables_of_contents_native()[0];
    ContentsOptions {
        headings: info.headings,
        outline: info.outline,
        levels: info.levels,
        styles: info.styles.clone(),
        title_marks: info.title_marks,
        tables: info.tables,
        pictures: info.pictures,
        equations: info.equations,
        leader: info.leader,
        auto_tab_right: info.auto_tab_right,
        links: info.links,
        titles: true,
    }
}

/// All that a table of contents writes into the file: for each paragraph its style, its format with the tabs, the format
/// of each letter, and the fields.
fn written(doc: &HwpDocument) -> Vec<String> {
    let info = &doc.document().doc_info;
    let contents = &doc.tables_of_contents_native()[0];
    paragraphs(doc)[contents.place.para..=contents.end_para]
        .iter()
        .map(|paragraph| {
            let style = &info.styles[paragraph.style_id as usize].local_name;
            let mut shape = info.para_shapes[paragraph.para_shape_id as usize].clone();
            let tab = &info.tab_defs[shape.tab_def_id as usize];
            let tab = format!(
                "{} {} {:?}",
                tab.auto_tab_left, tab.auto_tab_right, tab.tabs
            );
            (shape.raw_data, shape.tab_def_id) = (None, 0);
            let letters: Vec<String> = (0..paragraph.text.chars().count())
                .map(|at| {
                    let id = paragraph.char_shape_id_at(at).unwrap();
                    let mut letters = info.char_shapes[id as usize].clone();
                    letters.raw_data = None;
                    format!("{letters:?}")
                })
                .collect();
            let changes: Vec<(usize, &String)> = letters
                .iter()
                .enumerate()
                .filter(|(at, letter)| *at == 0 || letters[at - 1] != **letter)
                .collect();
            let fields: Vec<String> = paragraph
                .controls
                .iter()
                .map(|control| match control {
                    Control::Field(field) => format!(
                        "{:?} {} {} {} {:?} {:?}",
                        field.field_type,
                        field.command,
                        field.properties,
                        field.extra_properties,
                        field.instance_id,
                        field.parameters
                    ),
                    other => panic!("{other:?}"),
                })
                .collect();
            let ranges: Vec<(usize, usize)> = paragraph
                .field_ranges
                .iter()
                .map(|range| (range.start_char_idx, range.end_char_idx))
                .collect();
            let ends = paragraph.orphan_field_ends.len();
            format!(
                "{:?}\n{style}\n{shape:?}\n{tab}\n{changes:#?}\n{fields:#?}\n{ranges:?} {ends}",
                paragraph.text
            )
        })
        .collect()
}

#[test]
fn an_update_of_the_contents_of_hancom_changes_nothing() {
    for path in CONTENTS {
        let mut doc = open(path);
        let before = written(&doc);
        let id = doc.tables_of_contents_native()[0].field_id;
        let report = doc.update_table_of_contents_native(id).unwrap();
        assert!(report.ok && report.skipped.is_empty(), "{path}: {report:?}");
        assert!(
            report.added.is_empty() && report.removed.is_empty(),
            "{path}: {report:?}"
        );
        assert_eq!(report.changed, 0, "{path}: {:#?}", texts(&doc));
        assert_eq!(written(&doc), before, "{path}");
    }
}

#[test]
fn a_new_table_of_contents_is_equal_to_the_one_of_hancom() {
    for path in CONTENTS {
        let mut doc = open(path);
        let hancom = written(&doc);
        let options = options(&doc);
        let old = doc.tables_of_contents_native()[0].clone();
        let (first, last) = (old.place.para, old.end_para);
        // The caret of the author was in an empty paragraph with the first style.
        let mut before = doc.document().clone();
        let style = &before.doc_info.styles[0];
        let mut caret = Paragraph::new_empty();
        caret.para_shape_id = style.para_shape_id;
        caret.char_shapes = vec![CharShapeRef {
            start_pos: 0,
            char_shape_id: u32::from(style.char_shape_id),
        }];
        let section = &mut before.sections[0];
        section.paragraphs.splice(first..=last, [caret]);
        section.raw_stream = None;
        doc.set_document(before);
        let made = doc
            .create_table_of_contents_native(0, first, 0, &options)
            .unwrap();
        assert!(made.ok, "{path}: {made:?}");
        // A file in the same format, because each format has some values that the other one does not have.
        let [hwpx, hwp] = saved(&doc);
        let ours = written(if path == HWP { &hwp } else { &hwpx });
        assert_eq!(ours.len(), hancom.len(), "{path}");
        for (ours, hancom) in ours.iter().zip(&hancom) {
            assert_eq!(ours, hancom, "{path}");
        }
    }
}

/// `issue8483-report.txt` has the lines that Hancom's program wrote into this report of 120 pages, with its page
/// numbers. The report has no style for a table of contents, and most of its tables and pictures have no caption.
#[test]
fn a_long_report_has_the_lines_and_the_pages_of_hancom() {
    let hancom =
        std::fs::read_to_string("tests/fixtures/contents_and_references/issue8483-report.txt")
            .unwrap();
    let mut doc = open("samples/issue8483/report.hwp");
    let options = ContentsOptions {
        tables: true,
        pictures: true,
        equations: true,
        ..ContentsOptions::default()
    };
    let made = doc
        .create_table_of_contents_native(0, 0, 0, &options)
        .unwrap();
    let ours = texts(&doc)[made.para..=made.end_para].join("\n") + "\n";
    assert_eq!(ours, hancom);
    let info = &doc.document().doc_info;
    for line in &paragraphs(&doc)[made.para..=made.end_para] {
        let shape = &info.para_shapes[line.para_shape_id as usize];
        assert_eq!((line.style_id, shape.margin_left, shape.indent), (0, 0, 0));
        let tab = &info.tab_defs[shape.tab_def_id as usize];
        assert!(!tab.auto_tab_left);
        let stop = &tab.tabs[0];
        assert_eq!(
            (stop.position, stop.tab_type, stop.fill_type),
            (90708, 1, 3)
        );
    }
}

/// The dialog for cross references in Hancom's program does not accept a target with a number of 8 or less.
#[test]
fn new_numbers_are_large_enough_for_hancom() {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    doc.insert_text_native(0, 0, 0, "장").unwrap();
    let styles = &doc.document().doc_info.styles;
    let first = styles.iter().position(|s| s.local_name == "개요 1");
    doc.apply_style_native(0, 0, first.unwrap()).unwrap();
    doc.split_paragraph_native(0, 0, 1, None).unwrap();
    doc.create_table_native(0, 1, 0, 1, 1).unwrap();
    let numbers = |doc: &HwpDocument| -> Vec<u32> {
        let list = paragraphs(doc);
        let table = list.iter().flat_map(|p| &p.controls).find_map(|control| {
            let Control::Table(table) = control else {
                return None;
            };
            Some(table.common.instance_id)
        });
        vec![list[0].instance_id().unwrap_or(0), table.unwrap()]
    };
    // In HWPX, each paragraph gets a number at the save.
    let [hwpx, _] = saved(&doc);
    assert!(numbers(&hwpx).iter().all(|number| *number > 8));
    let options = ContentsOptions {
        tables: true,
        ..ContentsOptions::default()
    };
    let list = doc.document().sections[0].paragraphs.len();
    doc.create_table_of_contents_native(0, list - 1, 0, &options)
        .unwrap();
    assert!(numbers(&doc).iter().all(|number| *number > 8));
}

/// Hancom's own references: to each kind of target, with each value that its dialog offers.
#[test]
fn an_update_of_the_references_of_hancom_changes_nothing() {
    for path in [HWPX, HWP] {
        let mut doc = open(path);
        let before = doc.cross_references_native();
        assert_eq!(before.len(), 26);
        for reference in &before {
            assert!(
                reference.found && reference.content.is_some(),
                "{reference:?}"
            );
        }
        let report = doc.update_cross_references_native().unwrap();
        assert_eq!((report.total, report.changed), (26, 0), "{path}");
        assert!(report.unresolved.is_empty(), "{:?}", report.unresolved);
        assert_eq!(doc.cross_references_native(), before, "{path}");
    }
}

#[test]
fn a_new_reference_is_equal_to_the_one_of_hancom() {
    /// The field, without its own number.
    fn written(doc: &HwpDocument, reference: &ReferenceInfo) -> String {
        let paragraph = &paragraphs(doc)[reference.place.para];
        let Control::Field(field) = &paragraph.controls[reference.control] else {
            unreachable!()
        };
        format!(
            "{:?} {} {} {} {:?} {:?} {:?} {}",
            field.field_type,
            field.command,
            field.properties,
            field.extra_properties,
            field.instance_id,
            field.parameters,
            paragraph
                .field_ranges
                .iter()
                .find(|range| range.control_idx == reference.control)
                .map(|range| range.end_field_id),
            reference.text
        )
    }
    for path in [HWPX, HWP] {
        let mut doc = open(path);
        let hancom = doc.cross_references_native();
        let wanted: Vec<String> = hancom.iter().map(|r| written(&doc, r)).collect();
        // Each new reference goes before the one of Hancom's program. From the last one, so that the places stay.
        for reference in hancom.iter().rev() {
            let Control::Field(field) =
                &paragraphs(&doc)[reference.place.para].controls[reference.control]
            else {
                unreachable!()
            };
            let target = doc.reference_place_native(&field.command).unwrap();
            let new = NewReference {
                place: reference.place.clone(),
                offset: reference.start,
                at_caret: false,
                target: ReferenceTargetAddress {
                    kind: reference.kind.unwrap(),
                    place: target.place,
                    control: target.control,
                },
                content: reference.content.unwrap(),
                link: reference.link,
            };
            let made = doc.insert_cross_reference_native(&new).unwrap();
            assert!(made.ok, "{new:?} {made:?}");
        }
        let [hwpx, hwp] = saved(&doc);
        let doc = if path == HWP { hwp } else { hwpx };
        let both = doc.cross_references_native();
        assert_eq!(both.len(), 2 * wanted.len());
        for (pair, wanted) in both.chunks(2).zip(&wanted) {
            assert_eq!(&written(&doc, &pair[0]), wanted, "{path}");
            assert_eq!(&written(&doc, &pair[1]), wanted, "{path}");
        }
    }
}

/// A note has no text to show, and Hancom's program offers no position for an endnote.
#[test]
fn a_target_offers_the_values_of_the_dialog_of_hancom() {
    let doc = open(HWPX);
    let targets = doc.reference_targets_native();
    let show = |kind: ReferenceKind| -> Vec<(String, String, usize)> {
        let own = targets.iter().filter(|target| target.kind == kind);
        own.map(|t| (t.number.clone(), t.text.clone(), t.contents.len()))
            .collect()
    };
    let row = |number: &str, text: &str, contents| (number.to_string(), text.to_string(), contents);
    assert_eq!(
        show(ReferenceKind::Table),
        [row("1", "표 1 분기별 결과", 4), row("2", "표 2", 4)]
    );
    assert_eq!(
        show(ReferenceKind::Picture),
        [row("1", "그림 1 시험에 쓴 그림", 4), row("2", "그림 2", 4)]
    );
    assert_eq!(
        show(ReferenceKind::Equation),
        [
            row("1", "수식 1 넓이를 구하는 식", 4),
            row("2", "수식 2", 4)
        ]
    );
    assert_eq!(show(ReferenceKind::Footnote)[0].2, 3);
    assert_eq!(show(ReferenceKind::Endnote)[0].2, 2);
}
