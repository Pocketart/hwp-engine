//! A picture can have no data, for example if it was a link to a file on another computer. Hancom's program then draws only
//! the caption, in its usual place. The caption is text of the document, but it was on no page.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::document_core::DocumentCore;
use rhwp::renderer::render_tree::{BoundingBox, PlaceholderKind, RenderNode, RenderNodeType};

fn open(file: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(file).unwrap()).unwrap()
}

#[derive(Default)]
struct Drawn {
    /// The text and the box of each line. `true` is a line of a caption.
    lines: Vec<(bool, String, BoundingBox)>,
    pictures: usize,
    empty_pictures: usize,
}

fn text_of(node: &RenderNode, out: &mut String) {
    if let RenderNodeType::TextRun(run) = &node.node_type {
        out.push_str(&run.text);
    }
    for child in &node.children {
        text_of(child, out);
    }
}

fn collect(node: &RenderNode, out: &mut Drawn) {
    match &node.node_type {
        RenderNodeType::TextLine(line) => {
            let mut text = String::new();
            text_of(node, &mut text);
            out.lines
                .push((line.caption_owner.is_some(), text, node.bbox));
        }
        RenderNodeType::Image(_) => out.pictures += 1,
        RenderNodeType::Placeholder(place) if place.kind == PlaceholderKind::MissingPicture => {
            out.empty_pictures += 1
        }
        _ => {}
    }
    for child in &node.children {
        collect(child, out);
    }
}

fn drawn(core: &DocumentCore, page: u32) -> Drawn {
    let mut out = Drawn::default();
    collect(&core.build_page_render_tree(page).unwrap().root, &mut out);
    out
}

#[test]
fn the_caption_is_where_the_pdf_has_it() {
    let core = open("samples/issue1891_external_bindata_link.hwpx");
    let page = drawn(&core, 24);
    assert_eq!((page.pictures, page.empty_pictures), (0, 1));
    let mut captions = page.lines.iter().filter(|(caption, ..)| *caption);
    let (_, text, frame) = captions.next().expect("the caption is on page 25");
    assert_eq!(text, "승하차구역 바닥표시방법");
    assert!(captions.next().is_none());
    // The letters in issue1891_external_bindata_link-2020.pdf, page 25: from 488.2 to 499.7 px.
    let middle = frame.y + frame.height / 2.0;
    assert!((middle - 493.9).abs() < 2.0, "{frame:?}");
}

/// Without the data of the pictures, each line of the document must stay where it is.
fn check_without_data(file: &str) {
    let with = open(file);
    let mut without = open(file);
    let mut document = without.document().clone();
    document.bin_data_content.clear();
    without.set_document(document);
    assert_eq!(with.page_count(), without.page_count());
    let (mut captions, mut empty) = (0, 0);
    for page in 0..with.page_count() {
        let (before, after) = (drawn(&with, page), drawn(&without, page));
        let same = before.lines.len() == after.lines.len()
            && before.lines.iter().zip(&after.lines).all(|(a, b)| {
                (a.0, &a.1) == (b.0, &b.1)
                    && (a.2.x - b.2.x).abs() < 0.01
                    && (a.2.y - b.2.y).abs() < 0.01
            });
        assert!(
            same,
            "{file}, page {}: {} lines, {} without data",
            page + 1,
            before.lines.len(),
            after.lines.len()
        );
        captions += after.lines.iter().filter(|(caption, ..)| *caption).count();
        empty += after.empty_pictures;
    }
    assert!(captions > 0 && empty > 0, "{file}: {captions} {empty}");
}

#[test]
fn captions_above_pictures_in_cells_stay() {
    check_without_data("samples/issue6284/child_policy_top_caption_charts.hwpx");
}

#[test]
fn captions_below_pictures_in_cells_stay() {
    check_without_data("samples/issue9419/kaf_appendix_2020.hwpx");
}

#[test]
fn captions_stay_in_an_hwp5_file() {
    check_without_data("samples/issue9379/kaf_appendix.hwp");
}
