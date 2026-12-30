//! An edit of a table composes the body paragraph that contains the table, and no other one.
//! The oracle for the pages is a full rebuild of the same document.
//! The document is made here, so no coordinate of a printed page is pinned.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::thread_body_paragraphs_composed;
use rhwp::error::HwpError;
use rhwp::model::control::Control;
use rhwp::model::table::CellSizeAxis;
use rhwp::renderer::font_environment::FontEnvironment;
use rhwp::wasm_api::HwpDocument;

const PARAGRAPHS: usize = 60;
const WORDS: &str = "가나다 라마바사 아자차 카타파하 abc 12 ";

type Path = Vec<(usize, usize, usize)>;

/// Makes the styles, lines, measurements and pages of the full document again. A change of the
/// fonts does this. The second change gives the first fonts back.
fn rebuild(doc: &mut HwpDocument) {
    let fonts = FontEnvironment::from_json(r#"{"id":"other","substitutions":{}}"#).unwrap();
    assert!(doc.set_font_environment(Some(fonts)).unwrap());
    assert!(doc.set_font_environment(None).unwrap());
}

/// Text, then a table with a caption and a merged cell, and a nested table with a merged cell.
/// The answer has the paragraph of the outer table and the paths of the two tables.
fn document(paragraphs: usize) -> (HwpDocument, usize, [Path; 2]) {
    let mut doc = HwpDocument::create_empty();
    doc.create_blank_document_native().unwrap();
    for para in 0..paragraphs {
        let text = WORDS.repeat(1 + para * 5 % 7);
        doc.insert_text_native(0, para, 0, &text).unwrap();
        doc.split_paragraph_native(0, para, text.chars().count(), None)
            .unwrap();
    }
    doc.create_table_ex_native(0, 5, 0, 6, 4, false, None, None)
        .unwrap();
    let (host, control) = doc.document().sections[0]
        .paragraphs
        .iter()
        .enumerate()
        .find_map(|(para, paragraph)| Some((para, table_in(&paragraph.controls)?)))
        .unwrap();
    let outer = vec![(control, 0, 0)];
    for cell in 0..24 {
        doc.insert_text_in_cell_native(0, host, control, cell, 0, 0, &WORDS.repeat(1 + cell % 3))
            .unwrap();
    }
    doc.merge_table_cells_by_path_native(0, host, &outer, 2, 0, 3, 1)
        .unwrap();
    doc.set_table_properties_by_path_native(0, host, &outer, r#"{"hasCaption":true}"#)
        .unwrap();
    doc.create_table_in_cell_by_path_native(
        0,
        host,
        &[(control, 5, 0)],
        0,
        4,
        3,
        None,
        None,
        false,
    )
    .unwrap();
    let Control::Table(table) = &doc.document().sections[0].paragraphs[host].controls[control]
    else {
        panic!("no table");
    };
    let (cell_para, inner) = table.cells[5]
        .paragraphs
        .iter()
        .enumerate()
        .find_map(|(para, paragraph)| Some((para, table_in(&paragraph.controls)?)))
        .unwrap();
    let nested = vec![(control, 5, cell_para), (inner, 0, 0)];
    for cell in 0..12 {
        let mut path = nested.clone();
        path[1].1 = cell;
        doc.insert_text_in_cell_by_path(0, host, &path, 0, "가나 12")
            .unwrap();
    }
    doc.merge_table_cells_by_path_native(0, host, &nested, 1, 1, 2, 2)
        .unwrap();
    (doc, host, [outer, nested])
}

fn table_in(controls: &[Control]) -> Option<usize> {
    controls
        .iter()
        .position(|control| matches!(control, Control::Table(_)))
}

fn pages(doc: &HwpDocument) -> Vec<String> {
    (0..doc.page_count())
        .map(|page| doc.get_page_layer_tree_native(page).unwrap())
        .collect()
}

#[test]
fn a_new_row_composes_one_paragraph() {
    for table in 0..2 {
        let work = |paragraphs: usize| {
            let (mut doc, host, tables) = document(paragraphs);
            let before = thread_body_paragraphs_composed();
            doc.insert_table_row_by_path_native(0, host, &tables[table], 0, true)
                .unwrap();
            thread_body_paragraphs_composed() - before
        };
        assert_eq!([work(8), work(PARAGRAPHS)], [1, 1], "table {table}");
    }
}

type Edit = (
    &'static str,
    fn(&mut HwpDocument, usize, &Path) -> Result<String, HwpError>,
);

const EDITS: &[Edit] = &[
    ("insert a row", |doc, host, path| {
        doc.insert_table_row_by_path_native(0, host, path, 1, true)
    }),
    ("insert a column", |doc, host, path| {
        doc.insert_table_column_by_path_native(0, host, path, 1, true)
    }),
    ("delete a row", |doc, host, path| {
        doc.delete_table_row_by_path_native(0, host, path, 2)
    }),
    ("delete a column", |doc, host, path| {
        doc.delete_table_column_by_path_native(0, host, path, 1)
    }),
    ("merge cells", |doc, host, path| {
        doc.merge_table_cells_by_path_native(0, host, path, 0, 0, 0, 2)
    }),
    ("split a cell", |doc, host, path| {
        doc.split_table_cell_into_by_path_native(0, host, path, 0, 0, 3, 2, true, false)
    }),
    ("split cells", |doc, host, path| {
        doc.split_table_cells_in_range_by_path_native(0, host, path, 0, 0, 0, 2, 2, 1, true)
    }),
    ("move an edge to the right", |doc, host, path| {
        let axis = CellSizeAxis::Width;
        doc.move_table_cell_edge_by_path_native(0, host, path, 0, (0, 0), axis, 900)
    }),
    ("move an edge down", |doc, host, path| {
        let axis = CellSizeAxis::Height;
        doc.move_table_cell_edge_by_path_native(0, host, path, 0, (0, 0), axis, 4000)
    }),
    ("make widths equal", |doc, host, path| {
        doc.move_table_cell_edge_by_path_native(
            0,
            host,
            path,
            0,
            (0, 0),
            CellSizeAxis::Width,
            900,
        )?;
        let axis = CellSizeAxis::Width;
        doc.equalize_table_cell_sizes_by_path_native(0, host, path, (0, 0, 0, 2), axis)
    }),
    ("make heights equal", |doc, host, path| {
        doc.move_table_cell_edge_by_path_native(
            0,
            host,
            path,
            0,
            (0, 0),
            CellSizeAxis::Height,
            4000,
        )?;
        let axis = CellSizeAxis::Height;
        doc.equalize_table_cell_sizes_by_path_native(0, host, path, (0, 0, 1, 0), axis)
    }),
    ("make a cell higher", |doc, host, path| {
        doc.resize_table_cells_by_cell_path_native(
            0,
            host,
            path,
            r#"[{"cellIdx":0,"heightDelta":24000},{"cellIdx":1,"heightDelta":24000},{"cellIdx":2,"heightDelta":24000},{"cellIdx":3,"heightDelta":24000}]"#,
        )
    }),
    ("scale the table", |doc, host, path| {
        doc.scale_table_by_path_native(0, host, path, Some(20_000), Some(40_000))
    }),
    ("a new border and margin of a cell", |doc, host, path| {
        doc.set_cell_properties_by_path_native(
            0,
            host,
            path,
            1,
            r##"{"applyInnerMargin":true,"paddingLeft":2000,"paddingTop":1500,"borderLeft":{"type":2,"width":6,"color":"#ff0000"},"fillType":"solid","fillColor":"#00ff00"}"##,
        )
    }),
    ("a new border of a zone", |doc, host, path| {
        doc.set_cell_zone_properties_by_path_native(
            0,
            host,
            path,
            0,
            0,
            1,
            1,
            r##"{"borderLeft":{"type":2,"width":6,"color":"#ff0000"},"fillType":"solid","fillColor":"#00ff00"}"##,
        )
    }),
    ("known border numbers", |doc, host, path| {
        doc.apply_cell_border_fill_ids_by_path_native(
            0,
            host,
            path,
            r#"{"cells":[{"cellIdx":0,"id":1}]}"#,
        )
    }),
    ("table margins", |doc, host, path| {
        doc.set_table_properties_by_path_native(
            0,
            host,
            path,
            r#"{"paddingTop":900,"paddingLeft":1200,"cellSpacing":300}"#,
        )
    }),
    ("the caption", |doc, host, path| {
        doc.set_table_properties_by_path_native(
            0,
            host,
            path,
            r#"{"hasCaption":true,"captionDirection":2,"captionSpacing":2000}"#,
        )
    }),
];

/// Runs in one thread for each table, so that the test is short.
#[test]
fn each_edit_gives_the_pages_of_a_full_rebuild() {
    std::thread::scope(|scope| {
        for table in 0..2 {
            scope.spawn(move || {
                let (original, _, _) = document(PARAGRAPHS / 3);
                let original = pages(&original);
                for (what, edit) in EDITS {
                    if table == 1 && *what == "the caption" {
                        continue; // The engine refuses a caption of a nested table.
                    }
                    let (mut doc, host, tables) = document(PARAGRAPHS / 3);
                    // The pages before the edit are known, as in the editor.
                    pages(&doc);
                    let answer = edit(&mut doc, host, &tables[table])
                        .unwrap_or_else(|error| panic!("{what}, table {table}: {error}"));
                    let edited = pages(&doc);
                    // The first step moves an edge, and the second step can give the first sizes
                    // again. The rows of the nested table are not high enough to move an edge.
                    if !what.ends_with("equal") && (*what, table) != ("move an edge down", 1) {
                        assert!(edited != original, "{what}, table {table}: {answer}");
                    }
                    rebuild(&mut doc);
                    assert!(
                        edited == pages(&doc),
                        "{what}, table {table}: other pages after a rebuild"
                    );
                }
            });
        }
    });
}

#[test]
fn new_column_widths_give_the_pages_of_a_full_rebuild() {
    let (mut doc, host, [outer, _]) = document(PARAGRAPHS / 3);
    let original = pages(&doc);
    doc.set_table_column_widths_native(0, host, outer[0].0, vec![9000, 14_000, 7000, 8000])
        .unwrap();
    let edited = pages(&doc);
    assert!(edited != original);
    rebuild(&mut doc);
    assert!(edited == pages(&doc));
}
