//! The scan for characters that need a width from the browser builds a key one time for each style and character.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::browser_width_counters::thread_width_keys_built;
use rhwp::renderer::supplemental_metrics::{MetricBackend, MetricContext};
use rhwp::DocumentCore;
use std::collections::BTreeSet;

fn context() -> MetricContext {
    MetricContext {
        document_generation: 1,
        font_generation: 1,
        backend: MetricBackend::Canvas2d,
    }
}

#[test]
fn a_repeated_character_gets_one_key_in_each_style() {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    let text = "가😀나🎈다😀 ".repeat(20);
    for para in 0..10 {
        core.insert_text_native(0, para, 0, &text).unwrap();
        core.split_paragraph_native(0, para, text.chars().count(), None)
            .unwrap();
    }
    let once = |core: &mut DocumentCore| {
        let before = thread_width_keys_built();
        let list = core
            .collect_canvas_metric_requests(context())
            .unwrap()
            .requests;
        (thread_width_keys_built() - before, list)
    };
    let (keys, list) = once(&mut core);
    let characters: BTreeSet<_> = list.iter().map(|r| r.cluster.as_str()).collect();
    assert_eq!(characters, BTreeSet::from(["😀", "🎈"]));
    assert_eq!((keys, list.len()), (2, 2));

    // Another size is another style with entries of its own, also where only a part of a paragraph has it.
    for para in [2, 5] {
        core.apply_char_format_native(0, para, 0, 30, r#"{"fontSize":2000}"#)
            .unwrap();
    }
    let (keys, list) = once(&mut core);
    assert_eq!(list.len(), 4);
    assert!(keys <= list.len() as u64);
    assert!(list.windows(2).all(|pair| pair[0].key < pair[1].key));
}
