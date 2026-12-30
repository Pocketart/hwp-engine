//! A join of two paragraphs loses the letter format of an empty line, because no letter has it.
//! Undo gives the format back to both paragraphs. The documents are made here, except one sample.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::model::control::Control;
use rhwp::model::paragraph::{ParaMeta, Paragraph};
use rhwp::DocumentCore;

/// The places that have their own functions for a join and for its undo.
#[derive(Clone, Copy, Debug)]
enum Place {
    Body,
    Cell,
    CellByPath,
    Header,
    Footnote,
    Endnote,
}

const PLACES: [Place; 6] = [
    Place::Body,
    Place::Cell,
    Place::CellByPath,
    Place::Header,
    Place::Footnote,
    Place::Endnote,
];
const HUGE: &str = r##"{"fontSize":4000,"bold":true,"textColor":"#ff0000"}"##;

struct Editor {
    doc: DocumentCore,
    place: Place,
    host: usize,
    control: usize,
}

impl Editor {
    /// `text` (10 pt), an empty line (40 pt, bold, red) and `more` (10 pt).
    fn new(place: Place) -> Self {
        let mut editor = Self::with_one_format(place);
        editor.format_empty_line();
        editor
    }

    /// The same three paragraphs, all with 10 pt.
    fn with_one_format(place: Place) -> Self {
        let mut doc = DocumentCore::new_empty();
        doc.create_blank_document_native().unwrap();
        doc.insert_text_native(0, 0, 0, "before").unwrap();
        match place {
            Place::Body => doc.delete_text_native(0, 0, 0, 6).map(|_| ()).unwrap(),
            Place::Cell | Place::CellByPath => doc
                .create_table_ex_native(0, 0, 0, 1, 1, false, None, None)
                .map(|_| ())
                .unwrap(),
            Place::Header => doc
                .create_header_footer_native(0, true, 0)
                .map(|_| ())
                .unwrap(),
            Place::Footnote => doc.insert_footnote_native(0, 0, 2).map(|_| ()).unwrap(),
            Place::Endnote => doc.insert_endnote_native(0, 0, 2).map(|_| ()).unwrap(),
        }
        let (host, control) = doc.document().sections[0]
            .paragraphs
            .iter()
            .enumerate()
            .find_map(|(host, para)| {
                para.controls
                    .iter()
                    .position(|control| {
                        matches!(
                            (place, control),
                            (Place::Cell | Place::CellByPath, Control::Table(_))
                                | (Place::Header, Control::Header(_))
                                | (Place::Footnote, Control::Footnote(_))
                                | (Place::Endnote, Control::Endnote(_))
                        )
                    })
                    .map(|control| (host, control))
            })
            .unwrap_or_default();
        let mut editor = Self {
            doc,
            place,
            host,
            control,
        };
        // A new note has a number and a blank. They stay in the first paragraph.
        editor.insert(0, editor.length(0), "text");
        editor.split(0, editor.length(0), None);
        editor.split(1, 0, None);
        editor.insert(2, 0, "more");
        editor
    }

    fn paragraphs(&self) -> &[Paragraph] {
        let body = &self.doc.document().sections[0].paragraphs;
        if matches!(self.place, Place::Body) {
            return body;
        }
        match &body[self.host].controls[self.control] {
            Control::Table(table) => &table.cells[0].paragraphs,
            Control::Header(header) => &header.paragraphs,
            Control::Footnote(note) => &note.paragraphs,
            Control::Endnote(note) => &note.paragraphs,
            _ => unreachable!(),
        }
    }

    fn length(&self, para: usize) -> usize {
        self.paragraphs()[para].text.chars().count()
    }

    fn insert(&mut self, para: usize, offset: usize, text: &str) {
        let (host, control) = (self.host, self.control);
        let doc = &mut self.doc;
        match self.place {
            Place::Body => doc.insert_text_native(0, para, offset, text),
            Place::Cell => doc.insert_text_in_cell_native(0, host, control, 0, para, offset, text),
            Place::CellByPath => {
                doc.insert_text_in_cell_by_path(0, host, &[(control, 0, para)], offset, text)
            }
            Place::Header => {
                doc.insert_text_in_header_footer_native(0, true, 0, para, offset, text)
            }
            Place::Footnote | Place::Endnote => {
                doc.insert_text_in_footnote_native(0, host, control, para, offset, text)
            }
        }
        .unwrap();
    }

    fn split(&mut self, para: usize, offset: usize, meta: Option<ParaMeta>) {
        let (host, control) = (self.host, self.control);
        let doc = &mut self.doc;
        match self.place {
            Place::Body => doc.split_paragraph_native(0, para, offset, meta),
            Place::Cell => {
                doc.split_paragraph_in_cell_native(0, host, control, 0, para, offset, meta)
            }
            Place::CellByPath => {
                doc.split_paragraph_in_cell_by_path(0, host, &[(control, 0, para)], offset, meta)
            }
            Place::Header => {
                doc.split_paragraph_in_header_footer_native(0, true, 0, para, offset, meta)
            }
            Place::Footnote | Place::Endnote => {
                doc.split_paragraph_in_footnote_native(0, host, control, para, offset, meta)
            }
        }
        .unwrap();
    }

    /// Joins `para` with the paragraph before it. The data for undo goes through JSON, as in the
    /// editor.
    fn join(&mut self, para: usize) -> ParaMeta {
        let (host, control) = (self.host, self.control);
        let doc = &mut self.doc;
        let reply = match self.place {
            Place::Body => doc.merge_paragraph_native(0, para),
            Place::Cell => doc.merge_paragraph_in_cell_native(0, host, control, 0, para),
            Place::CellByPath => {
                doc.merge_paragraph_in_cell_by_path(0, host, &[(control, 0, para)])
            }
            Place::Header => doc.merge_paragraph_in_header_footer_native(0, true, 0, para),
            Place::Footnote | Place::Endnote => {
                doc.merge_paragraph_in_footnote_native(0, host, control, para)
            }
        }
        .unwrap();
        let reply: serde_json::Value = serde_json::from_str(&reply).unwrap();
        serde_json::from_value(reply["removedParaMeta"].clone()).unwrap()
    }

    fn format_empty_line(&mut self) {
        let (host, control) = (self.host, self.control);
        let doc = &mut self.doc;
        match self.place {
            Place::Body => doc.apply_char_format_native(0, 1, 0, 0, HUGE),
            Place::Cell | Place::CellByPath => {
                doc.apply_char_format_in_cell_by_path(0, host, &[(control, 0, 1)], 0, 0, HUGE)
            }
            // This function skips an empty line, so it formats a letter that goes away again.
            Place::Header => {
                doc.insert_text_in_header_footer_native(0, true, 0, 1, 0, "x")
                    .unwrap();
                doc.apply_char_format_in_header_footer_native(0, true, 0, 1, 0, 1, 1, HUGE)
                    .unwrap();
                doc.delete_text_in_header_footer_native(0, true, 0, 1, 0, 1)
            }
            // No engine function changes the letters of a note, so the test sets the id directly.
            Place::Footnote | Place::Endnote => {
                doc.apply_char_format_native(0, host, 0, 1, HUGE).unwrap();
                let shapes = &doc.document().doc_info.char_shapes;
                let huge = shapes.iter().position(|s| s.base_size == 4000).unwrap() as u32;
                let para = &mut doc.document_mut().sections[0].paragraphs[host];
                let paragraphs = match &mut para.controls[control] {
                    Control::Footnote(note) => &mut note.paragraphs,
                    Control::Endnote(note) => &mut note.paragraphs,
                    _ => unreachable!(),
                };
                paragraphs[1].char_shapes[0].char_shape_id = huge;
                // A letter that goes away again gives the line its new height.
                doc.insert_text_in_footnote_native(0, host, control, 1, 0, "x")
                    .unwrap();
                doc.delete_text_in_footnote_native(0, host, control, 1, 0, 1)
            }
        }
        .unwrap();
    }

    /// Text and letter formats of all paragraphs.
    fn content(&self) -> Vec<(String, Vec<(u32, u32)>)> {
        self.paragraphs()
            .iter()
            .map(|para| {
                let shapes = para.char_shapes.iter();
                (
                    para.text.clone(),
                    shapes.map(|s| (s.start_pos, s.char_shape_id)).collect(),
                )
            })
            .collect()
    }

    fn empty_line_size(&self) -> i32 {
        let id = self.paragraphs()[1].char_shapes[0].char_shape_id;
        self.doc.document().doc_info.char_shapes[id as usize].base_size
    }

    fn pages(&self) -> Vec<String> {
        (0..self.doc.page_count())
            .map(|page| self.doc.get_page_layer_tree_native(page).unwrap())
            .collect()
    }
}

#[test]
fn both_paragraphs_get_their_formats_back() {
    for place in PLACES {
        // The first join removes the empty line. The second join puts `more` into the empty line.
        for removed in [1, 2] {
            let mut editor = Editor::new(place);
            let (content, pages) = (editor.content(), editor.pages());
            assert_eq!(content.len(), 3, "{place:?}");
            assert_eq!(editor.empty_line_size(), 4000, "{place:?}");
            let joint = editor.length(removed - 1);
            for step in 0..3 {
                let meta = editor.join(removed);
                assert_eq!(editor.content().len(), 2);
                editor.split(removed - 1, joint, Some(meta));
                assert_eq!(
                    editor.content(),
                    content,
                    "{place:?}, paragraph {removed}, step {step}"
                );
                assert!(
                    editor.pages() == pages,
                    "{place:?}, paragraph {removed}, step {step}"
                );
            }
        }
    }
}

#[test]
fn an_enter_continues_the_format_of_the_letter_before() {
    for place in PLACES {
        let mut editor = Editor::new(place);
        editor.join(1);
        editor.split(0, editor.length(0), None);
        let shapes = &editor.paragraphs()[1].char_shapes;
        let id = shapes[0].char_shape_id;
        assert_eq!(
            Some(id),
            editor.paragraphs()[0]
                .char_shapes
                .last()
                .map(|shape| shape.char_shape_id),
            "{place:?}"
        );
        assert_ne!(editor.empty_line_size(), 4000, "{place:?}");
    }
}

#[test]
fn equal_formats_need_no_undo_data() {
    for place in PLACES {
        for removed in [1, 2] {
            let mut editor = Editor::with_one_format(place);
            let (content, pages) = (editor.content(), editor.pages());
            let joint = editor.length(removed - 1);
            for _ in 0..2 {
                let meta = editor.join(removed);
                assert!(meta.join_formats.is_none(), "{place:?}, {removed}");
                editor.split(removed - 1, joint, Some(meta));
                assert_eq!(editor.content(), content, "{place:?}, {removed}");
                assert!(editor.pages() == pages, "{place:?}, {removed}");
            }
        }
    }
}

/// The editor can hold data from before this field.
#[test]
fn undo_data_without_formats_is_still_correct() {
    let mut editor = Editor::new(Place::Body);
    let meta = editor.join(1);
    let mut old = serde_json::to_value(&meta).unwrap();
    old.as_object_mut().unwrap().remove("join_formats").unwrap();
    editor.split(0, 4, Some(serde_json::from_value(old).unwrap()));
    assert_eq!(editor.content().len(), 3);
    assert_eq!(editor.paragraphs()[1].text, "");
}

#[test]
fn a_real_document_has_the_same_pages_after_undo() {
    let bytes =
        std::fs::read("samples/hwpx/government-plans/rda-2025-work-plan-brief.hwpx").unwrap();
    for removed in [35, 36] {
        let mut editor = Editor {
            doc: DocumentCore::from_bytes(&bytes).unwrap(),
            place: Place::Body,
            host: 0,
            control: 0,
        };
        assert_eq!(editor.paragraphs()[35].text, "");
        let (content, pages) = (editor.content(), editor.pages());
        let joint = editor.length(removed - 1);
        for _ in 0..2 {
            let meta = editor.join(removed);
            editor.split(removed - 1, joint, Some(meta));
            assert!(editor.content() == content, "paragraph {removed}");
            assert!(editor.pages() == pages, "paragraph {removed}");
        }
    }
}
