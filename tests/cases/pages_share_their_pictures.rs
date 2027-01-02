//! The document, its pages and their paint trees share the bytes of a picture. The engine changes a picture into PNG one
//! time, and it reads a picture one time to recognize it.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::file_counters::{thread_picture_bytes_read, thread_pictures_converted};
use rhwp::diagnostics::perf_counters::thread_page_tree_builds;
use rhwp::paint::{LayerNode, LayerNodeKind, PaintOp, RenderProfile};
use rhwp::renderer::render_tree::{ImageNode, RenderNode, RenderNodeType};
use rhwp::DocumentCore;
use std::collections::BTreeMap;
use std::sync::Arc;

const REPORT: &str = "samples/issue10486/cheongju-taxi-report-173p.hwp";
const EXAM: &str = "samples/exam_kor.hwp";
/// The last page of the exam. Its four pictures have 65 MB.
const LARGEST_PAGE: u32 = 19;

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

fn nodes<'a>(node: &'a RenderNode, found: &mut Vec<&'a RenderNodeType>) {
    found.push(&node.node_type);
    node.children.iter().for_each(|child| nodes(child, found));
}

/// The pictures of a page before the paint tree.
fn pictures(doc: &DocumentCore, page: u32) -> Vec<ImageNode> {
    let tree = doc.build_page_render_tree(page).unwrap();
    let mut all = Vec::new();
    nodes(&tree.root, &mut all);
    let image = |node: &RenderNodeType| match node {
        RenderNodeType::Image(image) => Some(image.as_ref().clone()),
        _ => None,
    };
    all.into_iter().filter_map(image).collect()
}

/// The pictures of the paint tree of a page, and whether another form of the picture replaces it.
fn painted(doc: &DocumentCore, page: u32) -> Vec<(ImageNode, bool)> {
    fn collect(node: &LayerNode, found: &mut Vec<(ImageNode, bool)>) {
        match &node.kind {
            LayerNodeKind::Group { children, .. } => {
                children.iter().for_each(|n| collect(n, found))
            }
            LayerNodeKind::ClipRect { child, .. } | LayerNodeKind::ClipPath { child, .. } => {
                collect(child, found)
            }
            LayerNodeKind::Leaf { ops } => found.extend(ops.iter().filter_map(|op| match op {
                PaintOp::Image {
                    image, resolved, ..
                } => Some((image.as_ref().clone(), resolved.is_some())),
                _ => None,
            })),
        }
    }
    let tree = doc
        .build_page_layer_tree_shared_with_profile(page, RenderProfile::Screen)
        .unwrap();
    let mut found = Vec::new();
    collect(&tree.root, &mut found);
    found
}

#[test]
fn each_picture_is_converted_one_time_for_all_pages() {
    for path in [REPORT, EXAM] {
        let doc = open(path);
        let before = thread_pictures_converted();
        let mut shown: BTreeMap<u16, usize> = BTreeMap::new();
        for page in 0..doc.page_count() {
            for (image, _) in painted(&doc, page) {
                *shown.entry(image.bin_data_id).or_default() += 1;
            }
        }
        let conversions = (thread_pictures_converted() - before) as usize;
        let places: usize = shown.values().sum();
        assert!(places > shown.len(), "{path}: no picture is on two pages");
        assert!(
            conversions <= shown.len(),
            "{path}: {conversions} conversions of {} pictures in {places} places",
            shown.len()
        );

        let all = thread_pictures_converted();
        for page in (0..doc.page_count()).step_by(9) {
            doc.render_page_svg_native(page).unwrap();
            doc.get_page_layer_tree_native(page).unwrap();
            doc.get_page_overlay_images_native(page).unwrap();
        }
        assert_eq!(thread_pictures_converted(), all, "{path}");
    }
}

#[test]
fn pages_share_the_bytes_of_a_picture() {
    let doc = open(REPORT);
    let mut first: BTreeMap<u16, Arc<[u8]>> = BTreeMap::new();
    let mut again = 0;
    for page in 0..20 {
        let of_page = pictures(&doc, page);
        let of_paint_tree = painted(&doc, page).into_iter().map(|(image, _)| image);
        for image in of_page.into_iter().chain(of_paint_tree) {
            let Some(data) = image.data else { continue };
            if let Some(other) = first.get(&image.bin_data_id) {
                assert!(Arc::ptr_eq(&data, other), "{} on {page}", image.bin_data_id);
                again += 1;
            }
            first.insert(image.bin_data_id, data);
        }
    }
    assert!(again > first.len(), "{again} places of {}", first.len());
}

#[test]
fn a_page_with_many_large_pictures_is_built_one_time() {
    let doc = open(EXAM);
    let before = thread_page_tree_builds();
    for _ in 0..3 {
        doc.get_page_control_layout_native(LARGEST_PAGE).unwrap();
        doc.hit_test_native(LARGEST_PAGE, 300.0, 300.0).unwrap();
        painted(&doc, LARGEST_PAGE);
    }
    assert_eq!(thread_page_tree_builds() - before, 1);
}

#[test]
fn a_letter_does_not_read_the_pictures_of_its_page() {
    let mut doc = open(EXAM);
    let tree = doc.build_page_render_tree(LARGEST_PAGE).unwrap();
    let mut all = Vec::new();
    nodes(&tree.root, &mut all);
    let (section, para) = all
        .into_iter()
        .find_map(|node| match node {
            RenderNodeType::TextRun(run) if run.cell_context.is_none() => {
                run.section_index.zip(run.para_index)
            }
            _ => None,
        })
        .unwrap();
    let mut letter = || {
        let before = thread_picture_bytes_read();
        doc.insert_text_native(section, para, 0, "가").unwrap();
        assert!(painted(&doc, LARGEST_PAGE).iter().any(|(_, other)| *other));
        thread_picture_bytes_read() - before
    };
    let first = letter();
    assert!(
        first > 60_000_000,
        "the page has only {first} bytes of pictures"
    );
    assert_eq!([letter(), letter()], [0, 0]);
}
