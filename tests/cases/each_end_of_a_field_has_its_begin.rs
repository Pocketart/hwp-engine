//! A field can begin in one paragraph and end in a later one of the same list. Hancom's program does not open a HWPX file
//! with the end of a field that is not open. So after each command that moves, copies or deletes paragraphs, each begin
//! has one end in its own list, and no other list has an end of it. The test looks at the document and at the files.
#![cfg(not(target_arch = "wasm32"))]
use nothing_lost::lost_letters::{hidden, rest};
use nothing_lost::{open, proof, Pages};
use rhwp::document_core::{TableToText, TextToTable};
use rhwp::model::control::Control;
use rhwp::model::document::Document;
use rhwp::model::paragraph::Paragraph;
use rhwp::model::shape::ShapeObject;
use rhwp::wasm_api::HwpDocument;
use serde_json::{json, Value};
use std::io::{Cursor, Read};

#[allow(dead_code)]
mod everything_in {
    include!("../common/everything_in.rs");
}
#[allow(dead_code)]
mod nothing_lost {
    include!("../common/nothing_lost.rs");
}

/// Forms, notices and reports with a field over several paragraphs of the body.
const FORMS: [&str; 10] = [
    "samples/issue2813/dangjik_dutylog.hwpx",
    "samples/issue4599/36374873_night_guard_log.hwpx",
    "samples/issue6102/36360328_vehicle_inspection_expense.hwpx",
    "samples/issue6194/156494392_agri_press_release.hwpx",
    "samples/issue8735/whitespace_host_approval_table.hwpx",
    "samples/issue8773/field_led_wide_table_nofield.hwpx",
    "samples/issue8890/36400288_approval.hwpx",
    "samples/hwpx/korean-public-institutions/mois-public-impact-awards-2026.hwpx",
    "samples/contents_and_references/hancom-mac-cases-codes.hwpx",
    "samples/table-vpos-01.hwp",
];
/// Documents with such a field in a cell of a table.
const CELLS: [&str; 3] = [
    "samples/issue9060/86036-rowbreak-first-line-fragment.hwpx",
    "samples/issue9983/deleted-row.hwpx",
    "samples/issue3637/regulatory_impact_nested_table_escape.hwpx",
];

/// The number of the caption in the place of a cell.
const CAPTION: usize = 65534;

/// The fields of a list that are open at its end. `strict`: each end must have a begin.
fn open_in(list: &[Paragraph], strict: bool, place: &str) -> Vec<u32> {
    let mut open: Vec<u32> = Vec::new();
    for (at, paragraph) in list.iter().enumerate() {
        // An end can close a field of its own paragraph only as a range.
        for end in &paragraph.orphan_field_ends {
            let id = end.begin_id_ref;
            match open.iter().rposition(|open| *open == id) {
                Some(index) => drop(open.remove(index)),
                None => assert!(
                    !strict,
                    "{place}, paragraph {at}: the end of field {id} has no begin"
                ),
            }
        }
        for (index, control) in paragraph.controls.iter().enumerate() {
            if let Control::Field(field) = control {
                let ranges = paragraph.field_ranges.iter();
                match ranges.filter(|range| range.control_idx == index).count() {
                    0 => open.push(field.field_id),
                    1 => {}
                    n => panic!(
                        "{place}, paragraph {at}: field {} has {n} ends",
                        field.field_id
                    ),
                }
            }
        }
    }
    open
}

/// The number of fields. All lists of the document are right, also in cells, captions, text boxes and notes.
fn fields_of(document: &Document, strict: bool, place: &str) -> usize {
    fn list(list: &[Paragraph], strict: bool, place: &str) -> usize {
        let open = open_in(list, strict, place);
        assert_eq!(open, Vec::<u32>::new(), "{place}: fields without an end");
        list.iter()
            .flat_map(|paragraph| &paragraph.controls)
            .map(|control| object(control, strict, place))
            .sum()
    }
    fn shape(one: &ShapeObject, strict: bool, place: &str) -> usize {
        let mut count = 0;
        if let Some(drawing) = one.drawing() {
            count += drawing
                .text_box
                .iter()
                .map(|text| list(&text.paragraphs, strict, place))
                .sum::<usize>();
            count += drawing
                .caption
                .iter()
                .map(|text| list(&text.paragraphs, strict, place))
                .sum::<usize>();
        }
        if let ShapeObject::Group(group) = one {
            count += group
                .children
                .iter()
                .map(|child| shape(child, strict, place))
                .sum::<usize>();
        }
        count
    }
    fn object(control: &Control, strict: bool, place: &str) -> usize {
        match control {
            Control::Table(table) => {
                let captions = table.caption.iter().map(|caption| &caption.paragraphs);
                let lists = table
                    .cells
                    .iter()
                    .map(|cell| &cell.paragraphs)
                    .chain(captions);
                lists.map(|one| list(one, strict, place)).sum()
            }
            Control::Shape(one) => shape(one, strict, place),
            Control::Picture(one) => one
                .caption
                .iter()
                .map(|text| list(&text.paragraphs, strict, place))
                .sum(),
            Control::Footnote(one) => list(&one.paragraphs, strict, place),
            Control::Endnote(one) => list(&one.paragraphs, strict, place),
            Control::Header(one) => list(&one.paragraphs, strict, place),
            Control::Footer(one) => list(&one.paragraphs, strict, place),
            Control::Field(one) => 1 + list(&one.memo_paragraphs, strict, place),
            _ => 0,
        }
    }
    document
        .sections
        .iter()
        .map(|section| list(&section.paragraphs, strict, place))
        .sum()
}

/// How many fields the sections of the HWPX file have. Each end closes a field that is open in the same list.
fn fields_of_file(name: &str, doc: &HwpDocument) -> usize {
    let bytes = doc.export_hwpx_native().unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
    // The body, and then each list in a list.
    let mut lists: Vec<Vec<String>> = vec![Vec::new()];
    let mut count = 0;
    for section in 0.. {
        let Ok(mut entry) = archive.by_name(&format!("Contents/section{section}.xml")) else {
            break;
        };
        let mut xml = String::new();
        entry.read_to_string(&mut xml).unwrap();
        for tag in xml.split('<').skip(1) {
            let tag = tag.split('>').next().unwrap();
            let attribute = |name: &str| {
                let value = tag.split_once(&format!(" {name}=\"")).unwrap().1;
                value.split('"').next().unwrap().to_string()
            };
            if tag.starts_with("hp:subList") && !tag.ends_with('/') {
                lists.push(Vec::new());
            } else if tag.starts_with("/hp:subList") {
                let open = lists.pop().unwrap();
                assert_eq!(
                    open,
                    Vec::<String>::new(),
                    "{name}: fields of a list without an end"
                );
            } else if tag.starts_with("hp:fieldBegin") {
                lists.last_mut().unwrap().push(attribute("id"));
                count += 1;
            } else if tag.starts_with("hp:fieldEnd") {
                let (id, open) = (attribute("beginIDRef"), lists.last_mut().unwrap());
                let at = open.iter().position(|open| *open == id);
                let at = at.unwrap_or_else(|| panic!("{name}: the end of field {id} has no begin"));
                open.remove(at);
            }
        }
    }
    assert_eq!(
        lists,
        [Vec::<String>::new()],
        "{name}: fields without an end"
    );
    count
}

/// The fields of the document, of the HWPX file and of the HWP file. They are all right.
fn fields(name: &str, doc: &HwpDocument) -> usize {
    let count = fields_of(doc.document(), true, name);
    assert_eq!(
        fields_of_file(name, doc),
        count,
        "{name}: fields in the HWPX file"
    );
    let file = HwpDocument::from_bytes(&doc.export_hwp_with_adapter_snapshot().unwrap()).unwrap();
    assert_eq!(
        fields_of(file.document(), true, &format!("{name}, HWP file")),
        count,
        "{name}"
    );
    count
}

/// The first and the last paragraph of a field in this list.
fn field_in(list: &[Paragraph]) -> Option<(usize, usize)> {
    let has_end = |id: u32| {
        list.iter().position(|paragraph| {
            (paragraph.orphan_field_ends.iter()).any(|end| end.begin_id_ref == id)
        })
    };
    let mut begins = list.iter().enumerate().flat_map(|(at, paragraph)| {
        (paragraph.controls.iter()).filter_map(move |control| match control {
            Control::Field(field) => Some((at, field.field_id)),
            _ => None,
        })
    });
    begins.find_map(|(at, id)| Some((at, has_end(id)?)))
}

fn field_over_paragraphs(doc: &HwpDocument) -> (usize, usize) {
    field_in(&doc.document().sections[0].paragraphs).unwrap()
}

/// A cell of a table in the body with such a field: the paragraph, the table, the cell, and the field.
fn cell_with_a_field(doc: &HwpDocument) -> (usize, usize, usize, (usize, usize)) {
    for (para, paragraph) in doc.document().sections[0].paragraphs.iter().enumerate() {
        for (control, object) in paragraph.controls.iter().enumerate() {
            if let Control::Table(table) = object {
                for (cell, content) in table.cells.iter().enumerate() {
                    if let Some(field) = field_in(&content.paragraphs) {
                        return (para, control, cell, field);
                    }
                }
            }
        }
    }
    panic!("no cell has a field over several paragraphs")
}

fn length(doc: &HwpDocument, para: usize) -> usize {
    letters(&doc.document().sections[0].paragraphs[para])
}

fn letters(paragraph: &Paragraph) -> usize {
    paragraph.text.chars().count()
}

fn text_to_table(
    place: Value,
    start: usize,
    last: usize,
    end: usize,
    separator: &str,
) -> TextToTable {
    serde_json::from_value(json!({
        "range": {"place": place, "start": start, "endPara": last, "end": end},
        "separator": {"kind": separator},
    }))
    .unwrap()
}

/// A command on a part of the field, then an undo.
fn check(
    name: &str,
    doc: &mut HwpDocument,
    what: &str,
    kept: bool,
    act: impl FnOnce(&mut HwpDocument),
) {
    let before = fields(name, doc);
    let undo = doc.save_snapshot_native();
    act(doc);
    let place = format!("{name}, {what}");
    let after = fields(&place, doc);
    assert!(
        !kept || after == before,
        "{place}: {before} fields became {after}"
    );
    doc.restore_snapshot_native(undo).unwrap();
    assert_eq!(fields(&format!("{place}, undo"), doc), before);
}

#[test]
fn a_table_from_a_part_of_a_field_has_the_end_in_the_cell_of_the_begin() {
    for name in FORMS {
        let mut doc = open(name);
        let (first, last) = field_over_paragraphs(&doc);
        let middle = (first + last) / 2;
        let whole = (first, 0, last, length(&doc, last));
        let begin = (first, 0, middle, length(&doc, middle));
        let end = (last, 0, last, length(&doc, last));
        for (what, (from, start, to, end)) in
            [("all", whole), ("the begin", begin), ("the end", end)]
        {
            for separator in ["auto", "space"] {
                let empty = from == to && start == end;
                if empty || (what == "the begin" && middle == last) {
                    continue;
                }
                let command = text_to_table(
                    json!({"section": 0, "para": from}),
                    start,
                    to,
                    end,
                    separator,
                );
                let what = format!("{what} to a table, {separator}");
                // In these two, a table of the text is wider than its new cell.
                let wide = ["vehicle_inspection_expense", "whitespace_host_approval"];
                let fits = !wide.iter().any(|part| name.contains(part));
                if separator == "auto" && what.starts_with("the begin") && fits {
                    proof(&what, &mut open(name), Pages::Count, |doc| {
                        doc.text_to_table_native(&command).unwrap();
                    });
                }
                check(name, &mut doc, &what, true, |doc| {
                    doc.text_to_table_native(&command).unwrap();
                });
            }
        }
    }
}

#[test]
fn a_table_in_a_cell_and_its_text_keep_the_ends() {
    for name in CELLS {
        let mut doc = open(name);
        let (para, control, cell, (first, last)) = cell_with_a_field(&doc);
        let Control::Table(table) = &doc.document().sections[0].paragraphs[para].controls[control]
        else {
            unreachable!();
        };
        let list = &table.cells[cell].paragraphs;
        let (end, all) = (letters(&list[last]), list.len());
        for (what, from, to) in [
            ("all", first, last),
            ("the begin", first, last - 1),
            ("the end", last, last),
        ] {
            if from == to && letters(&list[from]) == 0 {
                continue;
            }
            let end = if to == last { end } else { letters(&list[to]) };
            let place = json!({"section": 0, "para": para, "cellPath": [[control, cell, from]]});
            let command = text_to_table(place, 0, to, end, "space");
            let what = format!("{what} of {all} paragraphs of a cell to a table");
            let mut copy = open(name);
            check(name, &mut copy, &what, true, |doc| {
                doc.text_to_table_native(&command).unwrap();
            });
        }
        let command: TableToText = serde_json::from_value(json!({
            "place": {"section": 0, "para": para}, "control": control, "separator": {"kind": "tab"},
        }))
        .unwrap();
        check(name, &mut doc, "a table to text", true, |doc| {
            doc.table_to_text_native(&command).unwrap();
        });
    }
}

/// A part of the field goes into a cell and into the caption of a table: as a copy, and with a cut.
#[test]
fn a_part_of_a_field_in_another_list_is_closed_there() {
    let mut cuts = 0;
    for name in FORMS {
        let mut doc = open(name);
        // The table is after all other text, so that no part has it.
        let count = doc.document().sections[0].paragraphs.len();
        let end = length(&doc, count - 1);
        let table = doc.create_table_native(0, count - 1, end, 2, 2).unwrap();
        let table: Value = serde_json::from_str(&table).unwrap();
        let at = |name: &str| table[name].as_u64().unwrap() as usize;
        let (para, control) = (at("paraIdx"), at("controlIdx"));
        doc.set_table_properties_native(0, para, control, r#"{"hasCaption":true}"#)
            .unwrap();
        let after = doc.document().sections[0].paragraphs.len() - para;
        // A cut removes paragraphs before the table.
        let paste = |doc: &mut HwpDocument, cell: usize| {
            let para = doc.document().sections[0].paragraphs.len() - after;
            let path = [(control, cell, 0)];
            doc.paste_internal_in_cell_by_path_logical_native(0, para, &path, 0)
                .unwrap();
        };
        let (first, last) = field_over_paragraphs(&doc);
        let end = length(&doc, last);
        let parts = [
            ("the begin", first, last - 1),
            ("the end", last, last),
            ("all", first, last),
        ];
        for (what, from, to) in parts {
            let end = if to == last { end } else { length(&doc, to) };
            if from == to && end == 0 {
                continue;
            }
            for (list, cell) in [("a cell", 1), ("the caption", CAPTION)] {
                check(
                    name,
                    &mut doc,
                    &format!("{what} copied into {list}"),
                    false,
                    |doc| {
                        doc.copy_selection_native(0, from, 0, to, end).unwrap();
                        paste(doc, cell);
                    },
                );
                check(
                    name,
                    &mut doc,
                    &format!("{what} cut into {list}"),
                    false,
                    |doc| {
                        doc.copy_selection_native(0, from, 0, to, end).unwrap();
                        // The command refuses some parts with an object.
                        if doc.delete_range_native(0, from, 0, to, end, None).is_ok() {
                            cuts += 1;
                            fields(&format!("{name}, {what}, after the cut"), doc);
                            paste(doc, cell);
                        }
                    },
                );
            }
        }
    }
    assert!(cuts > 20, "only {cuts} cuts");
}

#[test]
fn merged_and_divided_cells_keep_the_ends() {
    for name in CELLS {
        let mut doc = open(name);
        let (para, control, cell, _) = cell_with_a_field(&doc);
        let Control::Table(table) = &doc.document().sections[0].paragraphs[para].controls[control]
        else {
            unreachable!();
        };
        let (row, col) = (table.cells[cell].row, table.cells[cell].col);
        let (rows, columns) = (table.row_count, table.col_count);
        check(name, &mut doc, "a divided cell", true, |doc| {
            doc.split_table_cell_into_native(0, para, control, row, col, 2, 2, true, false)
                .unwrap();
        });
        check(name, &mut doc, "merged cells", true, |doc| {
            doc.merge_table_cells_native(0, para, control, 0, 0, rows - 1, columns - 1)
                .unwrap();
        });
    }
}

#[test]
fn a_deletion_of_the_last_paragraphs_closes_the_field() {
    for name in FORMS {
        let mut doc = open(name);
        let (first, last) = field_over_paragraphs(&doc);
        let count = doc.document().sections[0].paragraphs.len();
        check(name, &mut doc, "without the last paragraph", true, |doc| {
            doc.delete_paragraph_native(0, last).unwrap();
        });
        if last + 1 < count {
            let end = length(&doc, last + 1);
            let start = length(&doc, first);
            let has_objects = |para: usize| {
                let paragraph = &doc.document().sections[0].paragraphs[para];
                (paragraph.controls.iter()).any(|control| !matches!(control, Control::Field(_)))
            };
            if !has_objects(last + 1) && !has_objects(first) {
                check(
                    name,
                    &mut doc,
                    "without the text to the paragraph after it",
                    false,
                    |doc| {
                        doc.delete_range_native(0, first, start, last + 1, end, None)
                            .unwrap();
                    },
                );
            }
        }
    }
    for name in CELLS {
        let mut doc = open(name);
        let (para, control, cell, (first, last)) = cell_with_a_field(&doc);
        let Control::Table(table) = &doc.document().sections[0].paragraphs[para].controls[control]
        else {
            unreachable!();
        };
        let list = &table.cells[cell].paragraphs;
        let (start, end) = (letters(&list[first]), letters(&list[last]));
        check(
            name,
            &mut doc,
            "without the last text of a cell",
            true,
            |doc| {
                doc.delete_range_native(0, first, start, last, end, Some((para, control, cell)))
                    .unwrap();
            },
        );
    }
}

#[test]
fn sorted_paragraphs_have_the_end_after_the_begin() {
    for name in FORMS {
        let mut doc = open(name);
        let (first, last) = field_over_paragraphs(&doc);
        for down in [false, true] {
            let range = json!({"place": {"section": 0, "para": first}, "start": 0, "endPara": last, "end": length(&doc, last)});
            let command = json!({
                "part": {"kind": "lines", "range": range, "separator": {"kind": "tab"}, "join": false},
                "keys": [{"field": 0, "kind": if down { "lettersDown" } else { "letters" }}],
            });
            let command = serde_json::from_value(command).unwrap();
            check(name, &mut doc, "sorted", true, |doc| {
                doc.sort_native(&command).unwrap();
            });
        }
    }
}

#[test]
fn a_copy_of_the_last_paragraph_has_no_second_end() {
    for name in FORMS {
        let mut doc = open(name);
        let count = fields(name, &doc);
        let (_, last) = field_over_paragraphs(&doc);
        let end = length(&doc, last);
        proof(
            "a copy of the end of a field",
            &mut doc,
            Pages::Count,
            |doc| {
                doc.copy_selection_native(0, last, 0, last, end).unwrap();
                doc.paste_internal_native(0, 0, 0).unwrap();
            },
        );
        assert!(fields(name, &doc) >= count, "{name}");
        // The field still ends in its own paragraph.
        let (first, last_now) = field_over_paragraphs(&doc);
        assert!(
            first < last_now && last_now >= last,
            "{name}: {first} {last_now}"
        );
    }
}

#[test]
fn a_cut_and_a_paste_keep_the_field() {
    for name in FORMS {
        let mut doc = open(name);
        let (_, last) = field_over_paragraphs(&doc);
        let end = length(&doc, last);
        if end == 0 {
            continue;
        }
        check(
            name,
            &mut doc,
            "a cut and a paste of the end",
            true,
            |doc| {
                doc.copy_selection_native(0, last, 0, last, end).unwrap();
                doc.delete_range_native(0, last, 0, last, end, None)
                    .unwrap();
                doc.paste_internal_native(0, last, 0).unwrap();
            },
        );
    }
}

#[test]
fn without_the_first_paragraph_the_file_has_no_end() {
    for name in FORMS {
        let mut doc = open(name);
        let count = fields(name, &doc);
        let (first, last) = field_over_paragraphs(&doc);
        assert!(first < last, "{name}");
        doc.delete_paragraph_native(0, first).unwrap();
        assert!(fields_of_file(name, &doc) < count, "{name}");
        let file =
            HwpDocument::from_bytes(&doc.export_hwp_with_adapter_snapshot().unwrap()).unwrap();
        assert!(fields_of(file.document(), true, name) < count, "{name}");
    }
}

/// The guide text of a field is for a field without content. A table is content, also if the field has no letter. With the
/// guide text, the letters after the table were right of the page.
#[test]
fn a_field_with_only_a_table_shows_no_guide_text() {
    let mut doc = open("samples/issue8778/36495398-split-row-segments-reduced.hwpx");
    let before = hidden(&doc, true);
    // The field begins before the table and ends after the next one. The copy gets its end after the first table.
    doc.copy_selection_native(1, 3, 0, 4, 0).unwrap();
    doc.paste_internal_native(1, 10, 15).unwrap();
    let paragraph = &doc.document().sections[1].paragraphs[11];
    let [range] = paragraph.field_ranges.as_slice() else {
        panic!("the field of the copy has no end");
    };
    assert_eq!((range.end_char_idx, range.inner_slot_count), (0, 1));
    let text = "Đề xuất dự án: Việt Nam, Nguyễn, ữ ợ ẵ";
    doc.insert_text_native(1, 11, 12, text).unwrap();
    for file in [doc.export_hwpx_native().unwrap(), doc.export_hwp().unwrap()] {
        let opened = HwpDocument::from_bytes(&file).unwrap();
        for (doc, name) in [(&doc, "the screen"), (&opened, "a file")] {
            let lost = rest(&before, &hidden(doc, true));
            assert!(lost.is_empty(), "{name}: nobody can see {lost:?}");
        }
    }
}
