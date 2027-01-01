//! While a person types, the engine lays out the pages on the screen again and again. Their pictures stay decompressed,
//! also if there are more of them than the store of the engine usually keeps.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::file_counters::thread_images_decompressed;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;

/// The data of each picture of a page, in its order.
fn pictures(node: &RenderNode, out: &mut Vec<Vec<u8>>) {
    if let RenderNodeType::Image(image) = &node.node_type {
        out.extend(image.data.as_ref().map(|data| data.to_vec()));
    }
    for child in &node.children {
        pictures(child, out);
    }
}

/// Lays out the pages. Gives their pictures, and how many pictures it decompressed.
fn layout(doc: &DocumentCore, pages: [u32; 2]) -> (Vec<Vec<u8>>, u64) {
    let before = thread_images_decompressed();
    let mut out = Vec::new();
    for page in pages {
        pictures(&doc.build_page_render_tree(page).unwrap().root, &mut out);
    }
    (out, thread_images_decompressed() - before)
}

#[test]
fn a_new_layout_decompresses_no_picture_again() {
    // An exam with large pictures, and a manual with many small ones. The store usually keeps 8 MB and 16 pictures.
    let files = [
        ("samples/3-09월_교육_통합_2022.hwpx", [13, 14]),
        ("samples/2025 행정업무운영 편람(최종).hwpx", [237, 238]),
    ];
    for (path, pages) in files {
        let hwpx = DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap();
        let hwp = DocumentCore::from_bytes(&hwpx.export_hwp_with_adapter().unwrap()).unwrap();
        for (kind, doc) in [("hwpx", hwpx), ("hwp", hwp)] {
            let (first, _) = layout(&doc, pages);
            let size: usize = first.iter().map(Vec::len).sum();
            assert!(
                first.len() > 16 || size > 8 << 20,
                "{path} {kind}: {} pictures, {size} bytes",
                first.len()
            );
            // The store learns in the second layout which pictures it needs.
            layout(&doc, pages);
            for _ in 0..3 {
                let (again, decompressed) = layout(&doc, pages);
                assert_eq!(decompressed, 0, "{path} {kind}");
                assert!(again == first, "{path} {kind}: the same pictures");
            }
        }
    }
}
