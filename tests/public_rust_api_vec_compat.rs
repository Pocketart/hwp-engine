//! The interface of picture bytes for programs in Rust. A document gives `Vec<u8>`, and its pages share the bytes.

use std::sync::Arc;

use rhwp::model::bin_data::{BinDataBytes, BinDataContent};
use rhwp::model::document::Document;
use rhwp::model::image::ImageEffect;
use rhwp::model::style::ImageFillMode;
use rhwp::paint::{
    LayerNode, LayerOutputOptions, PageLayerTree, RenderProfile, ResolvedImageKind,
    ResolvedImagePayload, ResourceArena, TextSourceTable,
};
use rhwp::renderer::render_tree::{BoundingBox, ImageNode, PageBackgroundImage};

fn exhaustive_legacy_match(bytes: &BinDataBytes) -> usize {
    match bytes {
        BinDataBytes::Loaded(bytes) => bytes.len(),
        BinDataBytes::Lazy { .. } => 0,
    }
}

#[test]
fn a_document_gives_its_own_bytes_and_pages_share_them() {
    let bytes = BinDataBytes::Loaded(vec![1, 2, 3]);
    assert_eq!(exhaustive_legacy_match(&bytes), 3);

    let loaded: Vec<u8> = bytes.load();
    let limited: Option<Vec<u8>> = bytes.load_limited(3);
    assert_eq!(loaded, vec![1, 2, 3]);
    assert_eq!(limited, Some(vec![1, 2, 3]));

    let mut image = ImageNode::new(7, Some(vec![4, 5]));
    assert_eq!(image.data.as_deref(), Some(&[4, 5][..]));
    image.data = Some(vec![6, 7].into());

    let background = PageBackgroundImage {
        data: vec![8, 9].into(),
        fill_mode: ImageFillMode::FitToSize,
        brightness: 0,
        contrast: 0,
        effect: ImageEffect::RealPic,
    };
    let payload = ResolvedImagePayload {
        data: vec![10, 11].into(),
        mime: "image/png",
        kind: ResolvedImageKind::FormatConverted,
        suppress_effects: false,
    };

    assert_eq!(image.data.as_deref(), Some(&[6, 7][..]));
    assert_eq!(background.data[..], [8, 9]);
    assert_eq!(payload.data[..], [10, 11]);

    // #3455의 내부 epoch는 기존 공개 struct literal에 필드를 추가하지 않아야 한다.
    let _layer_tree = PageLayerTree {
        page_width: 100.0,
        page_height: 200.0,
        profile: RenderProfile::Screen,
        output_options: LayerOutputOptions::default(),
        root: LayerNode::leaf(BoundingBox::new(0.0, 0.0, 100.0, 200.0), None, Vec::new()),
        resources: ResourceArena::default(),
        text_sources: TextSourceTable::default(),
    };
}

#[test]
fn shared_in_memory_bytes_survive_document_snapshot_without_deep_copy() {
    let mut document = Document::default();
    document.bin_data_content.push(BinDataContent {
        id: 1,
        data: BinDataBytes::from_shared(vec![0x89, b'P', b'N', b'G']),
        extension: "png".to_string(),
    });

    let snapshot = document.clone();
    let original = document.bin_data_content[0].data.load_shared();
    let cloned = snapshot.bin_data_content[0].data.load_shared();

    assert!(Arc::ptr_eq(&original, &cloned));
    assert_eq!(&*original, &[0x89, b'P', b'N', b'G']);
}
