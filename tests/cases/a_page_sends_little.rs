//! What the editor reads before it paints a page is small. It has the numbers of the page and no picture, and it changes
//! if a picture behind or in front of the text changes.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::paint::{
    paint_op_replay_plane_with_layer, LayerNode, LayerNodeKind, PaintOp, PaintReplayPlane,
    RenderProfile,
};
use rhwp::renderer::render_tree::RenderLayerInfo;
use rhwp::DocumentCore;
use serde_json::Value;

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// The pictures, the pictures in the text, and the charts and OLE objects of a paint tree.
fn count(node: &LayerNode, above: Option<RenderLayerInfo>, found: &mut [u64; 3]) {
    let layer = node.layer.or(above);
    match &node.kind {
        LayerNodeKind::Group { children, .. } => {
            children.iter().for_each(|child| count(child, layer, found))
        }
        LayerNodeKind::ClipRect { child, .. } | LayerNodeKind::ClipPath { child, .. } => {
            count(child, layer, found)
        }
        LayerNodeKind::Leaf { ops } => {
            for op in ops {
                match op {
                    PaintOp::Image { .. } => {
                        found[0] += 1;
                        let plane = paint_op_replay_plane_with_layer(op, layer);
                        let beside_text = matches!(
                            plane,
                            PaintReplayPlane::BehindText | PaintReplayPlane::InFrontOfText
                        );
                        found[1] += u64::from(!beside_text);
                    }
                    PaintOp::RawSvg { .. } => found[2] += 1,
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn the_summary_of_each_page_is_small_and_counts_its_pictures() {
    for file in [
        "samples/exam_kor.hwp",
        "samples/k-water-rfp-2024.hwp",
        "samples/chart/원형/쪼개진원형.hwp",
        "samples/tac-img-02.hwpx",
        "samples/복학원서.hwp",
    ] {
        let doc = open(file);
        let (mut bytes, mut all) = (0, [0; 3]);
        for page in 0..doc.page_count() {
            let text = doc.get_page_plane_summary_native(page).unwrap();
            let summary: Value = serde_json::from_str(&text).unwrap();
            let tree = doc
                .build_page_layer_tree_shared_with_profile(page, RenderProfile::Screen)
                .unwrap();
            let mut found = [0; 3];
            count(&tree.root, None, &mut found);
            let counted = ["imageCount", "flowImageCount", "rawSvgCount"]
                .map(|name| summary[name].as_u64().unwrap());
            assert_eq!(counted, found, "{file}, page {}", page + 1);
            bytes += text.len();
            (0..3).for_each(|kind| all[kind] += found[kind]);
        }
        assert!(all[0] + all[2] > 0, "{file} has pictures or charts");
        let limit = 400 * doc.page_count() as usize;
        assert!(bytes < limit, "{file}: {bytes} bytes for {all:?}");
    }
}

#[test]
fn the_summary_changes_with_a_picture_beside_the_text() {
    let mut doc = open("samples/복학원서.hwp");
    let summary = |doc: &DocumentCore| -> Value {
        serde_json::from_str(&doc.get_page_plane_summary_native(0).unwrap()).unwrap()
    };
    let before = summary(&doc);
    assert!(before["hasBehind"] == true || before["hasFront"] == true);
    doc.insert_text_native(0, 0, 0, "가").unwrap();
    assert_eq!(
        summary(&doc)["overlay"],
        before["overlay"],
        "a letter in the same line does not move the picture"
    );

    let layout: Value =
        serde_json::from_str(&doc.get_page_control_layout_native(0).unwrap()).unwrap();
    let picture = layout["controls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|control| control["type"] == "image")
        .unwrap();
    let place =
        ["secIdx", "paraIdx", "controlIdx"].map(|name| picture[name].as_u64().unwrap() as usize);
    doc.set_picture_properties_native(place[0], place[1], place[2], r#"{"brightness":20}"#)
        .unwrap();
    assert_ne!(
        summary(&doc)["overlay"],
        before["overlay"],
        "a lighter picture"
    );
}
