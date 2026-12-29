//! An HWPX file keeps the outline levels 8 to 10 in a `case` of a switch. The name of this case
//! is not the same in all files. The default next to it has no heading.

use rhwp::model::style::HeadType;
use rhwp::DocumentCore;

fn outline_styles(doc: &DocumentCore) -> Vec<(String, HeadType, u8)> {
    let info = &doc.document().doc_info;
    (1..=10)
        .map(|level| {
            let name = format!("개요 {level}");
            let style = info
                .styles
                .iter()
                .find(|style| style.local_name == name)
                .unwrap_or_else(|| panic!("no style {name}"));
            let shape = &info.para_shapes[style.para_shape_id as usize];
            (name, shape.head_type, shape.para_level + 1)
        })
        .collect()
}

#[test]
fn ten_outline_styles_keep_their_levels() {
    let expected: Vec<_> = (1..=10u8)
        .map(|level| (format!("개요 {level}"), HeadType::Outline, level))
        .collect();
    for path in [
        "samples/hwpx/2026_oss_rst.hwpx",                  // `2021/metatag`
        "samples/cell_negative_offset_stack/grid2x2.hwpx", // `2016/paragraph`
    ] {
        let doc = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(outline_styles(&doc), expected, "{path}");
        let hwp = doc.export_hwp_with_adapter().unwrap();
        let hwpx = doc.export_hwpx_native().unwrap();
        for bytes in [hwp, hwpx] {
            let saved = DocumentCore::from_bytes(&bytes).unwrap();
            assert_eq!(outline_styles(&saved), expected, "saved {path}");
        }
    }
}
