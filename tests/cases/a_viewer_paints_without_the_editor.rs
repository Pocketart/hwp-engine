//! `rhwp::viewer` gives a page in each profile. `tools/viewer-check/check.mjs` paints with it in a worker.
use rhwp::paint::{LayerNode, LayerNodeKind, PaintOp, RenderProfile};
use rhwp::{viewer, DocumentCore};

fn words(node: &LayerNode, out: &mut String) {
    match &node.kind {
        LayerNodeKind::Group { children, .. } => children.iter().for_each(|c| words(c, out)),
        LayerNodeKind::ClipRect { child, .. } | LayerNodeKind::ClipPath { child, .. } => {
            words(child, out)
        }
        LayerNodeKind::Leaf { ops } => {
            for op in ops {
                if let PaintOp::TextRun { run, .. } = op {
                    out.push_str(&run.text);
                }
            }
        }
    }
}

#[test]
fn a_viewer_shows_the_prompt_of_an_empty_field_only_on_the_screen() {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    core.insert_text_native(0, 0, 0, "before after").unwrap();
    core.insert_click_here_field_at(0, 0, 7, "PROMPT", "", "f", true)
        .unwrap();
    let text = |profile| {
        let mut out = String::new();
        words(&viewer::layers(&core, 0, profile).unwrap().root, &mut out);
        out
    };
    assert!(text(RenderProfile::Screen).contains("PROMPT"));
    assert_eq!(text(RenderProfile::Print), "before after");

    let tree = viewer::layers(&core, 0, RenderProfile::Print).unwrap();
    let fonts: serde_json::Value = serde_json::from_str(&viewer::font_families(&tree)).unwrap();
    assert!(!fonts["requiredFontFamilies"].as_array().unwrap().is_empty());
    assert_eq!(fonts["requiredFontFamiliesComplete"], true);
    assert!(viewer::layers(&core, 1, RenderProfile::Print).is_err());
}
