//! `새 번호로 시작` gives a new number to pages, pictures, tables, equations, footnotes and endnotes.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::document_core::DocumentCore;
use rhwp::model::control::{AutoNumberType, Control};
use rhwp::model::paragraph::Paragraph;

/// Five paragraphs with one letter each.
fn document() -> DocumentCore {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    for paragraph in 0..5 {
        if paragraph > 0 {
            core.insert_paragraph_native(0, paragraph).unwrap();
        }
        core.insert_text_native(0, paragraph, 0, "가나").unwrap();
    }
    core
}

/// The numbers of the notes, and the numbers in the text of the notes and in the captions of the tables.
fn numbers(core: &DocumentCore) -> (Vec<u16>, Vec<u16>) {
    fn shown(paragraphs: &[Paragraph], out: &mut Vec<u16>) {
        for control in paragraphs.iter().flat_map(|para| &para.controls) {
            if let Control::AutoNumber(auto) = control {
                out.push(auto.assigned_number);
            }
        }
    }
    let (mut notes, mut inside) = (Vec::new(), Vec::new());
    for control in core.document().sections[0]
        .paragraphs
        .iter()
        .flat_map(|para| &para.controls)
    {
        match control {
            Control::Footnote(note) => {
                notes.push(note.number);
                shown(&note.paragraphs, &mut inside);
            }
            Control::Endnote(note) => {
                notes.push(note.number);
                shown(&note.paragraphs, &mut inside);
            }
            Control::Table(table) => {
                if let Some(caption) = &table.caption {
                    shown(&caption.paragraphs, &mut inside);
                }
            }
            _ => {}
        }
    }
    (notes, inside)
}

fn reopened(core: &DocumentCore) -> [DocumentCore; 2] {
    [
        core.export_hwp_native().unwrap(),
        core.export_hwpx_native().unwrap(),
    ]
    .map(|bytes| DocumentCore::from_bytes(&bytes).unwrap())
}

fn assert_kind(core: &DocumentCore, kind: AutoNumberType, number: u16) {
    let found: Vec<_> = core.document().sections[0]
        .paragraphs
        .iter()
        .flat_map(|para| &para.controls)
        .filter_map(|control| match control {
            Control::NewNumber(new) => Some((new.number_type, new.number)),
            _ => None,
        })
        .collect();
    assert_eq!(found, [(kind, number)]);
}

#[test]
fn notes_after_a_new_number_count_from_it() {
    for (kind, name) in [
        (AutoNumberType::Footnote, "footnote"),
        (AutoNumberType::Endnote, "endnote"),
    ] {
        let mut core = document();
        for paragraph in 0..4 {
            match kind {
                AutoNumberType::Footnote => core.insert_footnote_native(0, paragraph, 1),
                _ => core.insert_endnote_native(0, paragraph, 1),
            }
            .unwrap();
        }
        core.insert_new_number_of_kind_native(0, 2, &[], 0, 10, name)
            .unwrap();
        let wanted = vec![1, 2, 10, 11];
        assert_eq!(numbers(&core), (wanted.clone(), wanted.clone()), "{name}");
        for saved in reopened(&core) {
            assert_kind(&saved, kind, 10);
            assert_eq!(
                numbers(&saved),
                (wanted.clone(), wanted.clone()),
                "{name}, saved"
            );
        }

        // A new note takes the next number, and all notes after it move.
        match kind {
            AutoNumberType::Footnote => core.insert_footnote_native(0, 2, 2),
            _ => core.insert_endnote_native(0, 2, 2),
        }
        .unwrap();
        assert_eq!(numbers(&core).0, [1, 2, 10, 11, 12], "{name}, one more");

        // Without the new number, the notes count on.
        let code = match kind {
            AutoNumberType::Footnote => "새 각주 번호",
            _ => "새 미주 번호",
        };
        let erased = core
            .erase_control_codes_native(&[code.to_string()], None)
            .unwrap();
        assert_eq!(erased, 1);
        assert_eq!(numbers(&core).0, [1, 2, 3, 4, 5], "{name}, erased");
    }
}

#[test]
fn tables_after_a_new_number_count_from_it() {
    let mut core = document();
    for paragraph in (0..4).rev() {
        core.create_table_native(0, paragraph, 0, 1, 1).unwrap();
    }
    let hosts: Vec<(usize, usize)> = core.document().sections[0]
        .paragraphs
        .iter()
        .enumerate()
        .flat_map(|(index, para)| {
            para.controls
                .iter()
                .enumerate()
                .filter(|(_, control)| matches!(control, Control::Table(_)))
                .map(move |(control, _)| (index, control))
        })
        .collect();
    assert_eq!(hosts.len(), 4);
    for (para, control) in &hosts {
        core.set_table_properties_native(0, *para, *control, r#"{"hasCaption":true}"#)
            .unwrap();
    }
    assert_eq!(numbers(&core).1, [1, 2, 3, 4]);
    core.insert_new_number_of_kind_native(0, hosts[1].0, &[], 0, 7, "table")
        .unwrap();
    assert_eq!(numbers(&core).1, [1, 2, 7, 8]);
    for saved in reopened(&core) {
        assert_kind(&saved, AutoNumberType::Table, 7);
        assert_eq!(numbers(&saved).1, [1, 2, 7, 8]);
    }
}

#[test]
fn a_new_number_in_a_cell_counts_from_the_cell() {
    let mut core = document();
    core.create_table_native(0, 1, 0, 1, 1).unwrap();
    let (para, control) = core.document().sections[0]
        .paragraphs
        .iter()
        .enumerate()
        .find_map(|(index, para)| {
            let control = para
                .controls
                .iter()
                .position(|control| matches!(control, Control::Table(_)))?;
            Some((index, control))
        })
        .unwrap();
    core.insert_new_number_of_kind_native(0, para, &[(control, 0, 0)], 0, 5, "footnote")
        .unwrap();
    let last = core.document().sections[0].paragraphs.len() - 1;
    core.insert_footnote_native(0, 0, 1).unwrap();
    core.insert_footnote_native(0, last, 1).unwrap();
    assert_eq!(numbers(&core).0, [1, 5]);
}

#[test]
fn an_unknown_kind_changes_nothing() {
    let mut core = document();
    assert!(core
        .insert_new_number_of_kind_native(0, 0, &[], 0, 3, "chapter")
        .is_err());
    assert!(core.document().sections[0]
        .paragraphs
        .iter()
        .flat_map(|para| &para.controls)
        .all(|control| !matches!(control, Control::NewNumber(_))));
}
