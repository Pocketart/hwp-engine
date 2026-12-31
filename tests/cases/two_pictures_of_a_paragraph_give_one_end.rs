//! Two pictures of one paragraph that move to the next page put the text after them always at the same place.

use rhwp::DocumentCore;

#[test]
fn the_text_after_two_pictures_has_one_place() {
    let bytes = std::fs::read("samples/issue6882/synth_cell_enter_table_growth.hwp").unwrap();
    let pages = || {
        let mut doc = DocumentCore::from_bytes(&bytes).unwrap();
        doc.delete_table_row_native(0, 7, 0, 2).unwrap();
        for _ in 0..3 {
            doc.split_paragraph_native(0, 1, 0, None).unwrap();
        }
        (0..doc.page_count())
            .map(|page| doc.render_page_svg_native(page).unwrap())
            .collect::<Vec<_>>()
    };
    let first = pages();
    assert_eq!(first.len(), 2);
    // Each layout gives a new order to the placements of the pictures.
    for _ in 0..12 {
        assert!(pages() == first);
    }
}
