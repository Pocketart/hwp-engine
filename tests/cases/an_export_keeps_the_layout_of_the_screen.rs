//! An export needs the engine's own widths and the screen needs the widths of the browser. The change from one layout to
//! the other and back does not lay out the document again while it stays the same.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::browser_width_counters::thread_full_layouts;
use rhwp::diagnostics::perf_counters::WorkCounters;
use rhwp::document_core::CanvasMetricReply;
use rhwp::paint::profile::RenderProfile;
use rhwp::paint::LayerJsonOptions;
use rhwp::renderer::supplemental_metrics::{MetricBackend, MetricContext};
use rhwp::DocumentCore;

/// They have characters without a width, tables, page numbers in the body, or fonts in the file.
const SAMPLES: [&str; 4] = [
    "samples/k-water-rfp-2024.hwp",
    "tests/fixtures/issue_7076/ship-collision-analysis-form.hwp",
    "samples/basic/calendar_monthly.hwp",
    "samples/table-vpos-01.hwpx",
];

fn open(path: &str) -> DocumentCore {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// Wide enough to move lines, so that a mix of the two layouts is visible.
fn use_browser_widths(core: &mut DocumentCore, fonts: u64) {
    let context = MetricContext {
        document_generation: 1,
        font_generation: fonts,
        backend: MetricBackend::Canvas2d,
    };
    let batch = core.collect_canvas_metric_requests(context).unwrap();
    let replies = (batch.requests.into_iter())
        .map(|request| CanvasMetricReply {
            key: request.key,
            cluster: request.cluster,
            resolved_font: request.font.clone(),
            font: request.font,
            measured_advance_px: 31.0,
        })
        .collect();
    core.register_canvas_metric_replies(context, batch.revision, replies)
        .unwrap();
    core.select_canvas_metrics(true).unwrap();
}

fn screen(core: &DocumentCore) -> Vec<String> {
    (0..core.page_count())
        .map(|page| {
            core.get_canvas_page_layer_tree_with_options_native(
                page,
                RenderProfile::Screen,
                LayerJsonOptions {
                    omit_image_bytes: true,
                    omit_font_bytes: true,
                },
            )
            .unwrap()
        })
        .collect()
}

fn export(core: &mut DocumentCore, page: u32) -> String {
    core.select_canvas_metrics(false).unwrap();
    let svg = core.render_page_svg_native(page).unwrap();
    core.select_canvas_metrics(true).unwrap();
    svg
}

#[test]
fn pages_exported_one_at_a_time_need_one_more_layout() {
    let mut core = open(SAMPLES[0]);
    let own: Vec<_> = (0..core.page_count())
        .map(|page| core.render_page_svg_native(page).unwrap())
        .collect();
    use_browser_widths(&mut core, 1);
    let before = screen(&core);
    assert!(own.len() >= 10);

    core.forget_kept_layout();
    let layouts = thread_full_layouts();
    for (page, svg) in own.iter().enumerate() {
        assert!(*svg == export(&mut core, page as u32), "page {page}");
        assert!(core.canvas_metrics_active());
    }
    assert_eq!(thread_full_layouts() - layouts, 1);
    assert!(screen(&core) == before);

    // The caller can give the memory back.
    core.forget_kept_layout();
    assert!(own[0] == export(&mut core, 0));
    assert_eq!(thread_full_layouts() - layouts, 2);
}

#[test]
fn both_layouts_are_the_ones_of_a_new_document() {
    let mut different = 0;
    for path in SAMPLES {
        let mut core = open(path);
        let own: Vec<_> = (0..core.page_count())
            .map(|page| core.render_page_svg_native(page).unwrap())
            .collect();
        let narrow = screen(&core);
        use_browser_widths(&mut core, 1);
        let wide = screen(&core);
        different += usize::from(narrow != wide);
        for _ in 0..2 {
            core.select_canvas_metrics(false).unwrap();
            let again: Vec<_> = (0..core.page_count())
                .map(|page| core.render_page_svg_native(page).unwrap())
                .collect();
            assert!(again == own, "{path}");
            core.select_canvas_metrics(true).unwrap();
            assert!(screen(&core) == wide, "{path}");
        }
    }
    assert!(different > 0, "no sample has other pages");
}

fn export_all(doc: &mut DocumentCore) -> Vec<String> {
    doc.select_canvas_metrics(false).unwrap();
    let pages = (0..doc.page_count())
        .map(|page| doc.render_page_svg_native(page).unwrap())
        .collect();
    doc.select_canvas_metrics(true).unwrap();
    pages
}

/// The second document gets the same calls, but its export always does a new layout. The third one has no export.
#[test]
fn an_edit_a_setting_or_other_widths_need_a_new_layout() {
    let [mut core, mut new, mut plain] = [(); 3].map(|()| open(SAMPLES[0]));
    let mut compare = |step: &str, edit: &dyn Fn(&mut DocumentCore)| {
        for doc in [&mut core, &mut new, &mut plain] {
            edit(doc);
        }
        new.forget_kept_layout();
        let pages = export_all(&mut core);
        assert!(pages == export_all(&mut new), "export: {step}");
        assert!(pages == export_all(&mut core), "second export: {step}");
        assert!(screen(&core) == screen(&plain), "screen: {step}");
        pages
    };
    let mut before = compare("widths", &|doc| use_browser_widths(doc, 1));

    let para = (open(SAMPLES[0]).document().sections[0].paragraphs.iter())
        .position(|para| para.controls.is_empty() && para.text.chars().count() > 3)
        .unwrap();
    let long = "긴 문장을 여러 번 넣는다. ".repeat(40);
    for text in ["새 글 ", long.as_str()] {
        let after = compare(text, &|doc| {
            doc.insert_text_native(0, para, 1, text).unwrap();
        });
        assert!(after != before, "the export does not show the edit");
        before = after;
    }
    compare("an edit in the own widths", &|doc| {
        doc.select_canvas_metrics(false).unwrap();
        doc.delete_text_native(0, para, 0, 3).unwrap();
        doc.select_canvas_metrics(true).unwrap();
    });
    compare("other fonts", &|doc| use_browser_widths(doc, 2));
}

/// The engine has no width of its own for the added characters. With the widths of the browser they need more lines, so the
/// pages after them start at other places.
fn exam_with_added_lines() -> DocumentCore {
    let mut core = open("samples/exam_kor.hwp");
    let section = longest_section(&core);
    let paragraphs = &core.document().sections[section].paragraphs;
    let plain: Vec<_> = (0..paragraphs.len() * 6 / 10)
        .filter(|&para| {
            paragraphs[para].controls.is_empty() && paragraphs[para].text.chars().count() > 3
        })
        .collect();
    for para in plain.into_iter().step_by(3) {
        core.insert_text_native(section, para, 1, &"😀🎈".repeat(14))
            .unwrap();
    }
    core
}

fn longest_section(core: &DocumentCore) -> usize {
    let sections = &core.document().sections;
    (0..sections.len())
        .max_by_key(|&index| sections[index].paragraphs.len())
        .unwrap()
}

/// An edit starts the layout near its place, from pages of the layout before it. After an export these are the pages of
/// the screen, not those of the export.
#[test]
fn an_edit_after_an_export_continues_the_layout_of_the_screen() {
    let [mut core, mut plain] = [(); 2].map(|()| exam_with_added_lines());
    let own = core.page_count();
    for doc in [&mut core, &mut plain] {
        use_browser_widths(doc, 1);
    }
    // Without this the pages of the export are right on the screen too, and a mix is not visible.
    assert!(core.page_count() > own + 2, "{own} {}", core.page_count());
    let section = longest_section(&core);
    let mut shares = Vec::new();
    for tenth in [5, 9, 8, 3, 9] {
        let paragraphs = &core.document().sections[section].paragraphs;
        let count = paragraphs.len();
        let para = (count * tenth / 10..count)
            .find(|&para| {
                paragraphs[para].controls.is_empty() && paragraphs[para].text.chars().count() > 3
            })
            .unwrap();
        for doc in [&mut core, &mut plain] {
            let before = WorkCounters::current();
            doc.split_paragraph_native(section, para, 2, None).unwrap();
            let done = WorkCounters::current().since(before).typeset_paragraphs;
            shares.push(done as f64 / count as f64);
        }
        assert!(screen(&core) == screen(&plain), "Return at {tenth}0%");
        export_all(&mut core);
    }
    // Without this the test checks nothing: the edits must use the kept pages, also after an export.
    let last = &shares[shares.len() - 2..];
    assert!(last.iter().all(|&share| share < 0.7), "{shares:?}");
}
