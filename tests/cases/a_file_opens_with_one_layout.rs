//! A file that needs the widths of the browser opens with one full layout. The pages, the decisions of the opening and
//! the saved bytes are the same as with one layout for the engine's widths and a second one for the browser's widths.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::browser_width_counters::thread_full_layouts;
use rhwp::document_core::CanvasMetricReply;
use rhwp::paint::profile::RenderProfile;
use rhwp::paint::LayerJsonOptions;
use rhwp::renderer::font_environment::FontEnvironment;
use rhwp::renderer::supplemental_metrics::{MetricBackend, MetricContext};
use rhwp::DocumentCore;

/// They have tables, stored lines, no stored lines, page numbers in the body, HWP 3 content or fonts in the file.
const SAMPLES: [&str; 7] = [
    "samples/k-water-rfp-2024.hwp",
    "tests/fixtures/issue_7076/ship-collision-analysis-form.hwp",
    "samples/basic/calendar_monthly.hwp",
    "samples/table-vpos-01.hwpx",
    "samples/hwp3-sample.hwp",
    "samples/hwpx/issue_241.hwpx",
    "samples/field-01.hwp",
];

fn bytes(path: &str) -> Vec<u8> {
    let full = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    std::fs::read(full).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn context(fonts: u64) -> MetricContext {
    MetricContext {
        document_generation: 1,
        font_generation: fonts,
        backend: MetricBackend::Canvas2d,
    }
}

/// Wide enough to move lines. Returns how many widths the document needs.
fn use_browser_widths(core: &mut DocumentCore, fonts: u64, advance: f64) -> usize {
    let batch = core.collect_canvas_metric_requests(context(fonts)).unwrap();
    let count = batch.requests.len();
    let replies = (batch.requests.into_iter())
        .map(|request| CanvasMetricReply {
            key: request.key,
            cluster: request.cluster,
            resolved_font: request.font.clone(),
            font: request.font,
            measured_advance_px: advance,
        })
        .collect();
    core.register_canvas_metric_replies(context(fonts), batch.revision, replies)
        .unwrap();
    core.select_canvas_metrics(count > 0).unwrap();
    count
}

fn environment(core: &DocumentCore) -> Option<FontEnvironment> {
    let json = core
        .build_font_environment_from_available_programs(
            r#"{"programs":[],"publicFallbackBlockedSources":[]}"#,
        )
        .unwrap();
    serde_json::from_str(&json).unwrap()
}

fn pages(core: &DocumentCore) -> Vec<String> {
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

/// Everything that an opening decides once: stored lines, stored heights, the origin of the bytes, and warnings.
fn decisions(core: &DocumentCore) -> String {
    let document = core.document();
    let text = format!(
        "{:?}\n{:?}\n{:?}",
        document.sections,
        document.provenance,
        core.validation_report()
    );
    // The properties of a form field have a random order in this text.
    let mut parts: Vec<_> = text.split([',', '{', '}']).map(str::trim).collect();
    parts.sort_unstable();
    parts.concat()
}

#[test]
fn a_file_that_needs_browser_widths_opens_with_one_layout() {
    let data = bytes(SAMPLES[0]);
    let start = thread_full_layouts();
    let mut core = DocumentCore::from_bytes_before_layout(&data).unwrap();
    assert!(core.first_layout_waits());
    let fonts = environment(&core);
    core.set_font_environment(fonts).unwrap();
    assert!(use_browser_widths(&mut core, 1, 31.0) > 0);
    assert_eq!(thread_full_layouts(), start);
    assert!(core.finish_opening());
    assert_eq!(thread_full_layouts() - start, 1);
    assert!(core.page_count() > 0);
    // A second call does nothing.
    assert!(!core.finish_opening());
    assert_eq!(thread_full_layouts() - start, 1);
}

#[test]
fn pages_decisions_and_saved_bytes_are_the_same_as_with_two_layouts() {
    let mut with_widths = 0;
    for path in SAMPLES {
        let data = bytes(path);
        let mut before = DocumentCore::from_bytes(&data).unwrap();
        let mut now = DocumentCore::from_bytes_before_layout(&data).unwrap();
        for core in [&mut before, &mut now] {
            let fonts = environment(core);
            core.set_font_environment(fonts).unwrap();
            with_widths += use_browser_widths(core, 1, 31.0);
        }
        now.finish_opening();
        assert!(pages(&before) == pages(&now), "{path}: pages");
        assert!(decisions(&before) == decisions(&now), "{path}: decisions");

        for core in [&mut before, &mut now] {
            core.select_canvas_metrics(false).unwrap();
        }
        assert!(pages(&before) == pages(&now), "{path}: pages of an export");
        let saved = [&mut before, &mut now].map(|core| core.export_hwp_native().unwrap());
        assert!(saved[0] == saved[1], "{path}: saved HWP");
        let saved = [&mut before, &mut now].map(|core| core.export_hwpx_native().unwrap());
        assert!(saved[0] == saved[1], "{path}: saved HWPX");
    }
    assert!(with_widths > 0);
}

#[test]
fn an_edit_after_the_opening_gives_the_same_pages() {
    for path in SAMPLES {
        let data = bytes(path);
        let mut before = DocumentCore::from_bytes(&data).unwrap();
        let mut now = DocumentCore::from_bytes_before_layout(&data).unwrap();
        use_browser_widths(&mut before, 1, 31.0);
        use_browser_widths(&mut now, 1, 31.0);
        now.finish_opening();
        for core in [&mut before, &mut now] {
            core.insert_text_native(0, 0, 0, "새 글 ").unwrap();
        }
        assert!(pages(&before) == pages(&now), "{path}: insert");
        for core in [&mut before, &mut now] {
            core.delete_text_native(0, 0, 0, 4).unwrap();
        }
        assert!(pages(&before) == pages(&now), "{path}: delete");
        assert!(decisions(&before) == decisions(&now), "{path}: decisions");
    }
}

#[test]
fn without_browser_widths_a_file_opens_as_before() {
    for path in SAMPLES {
        let data = bytes(path);
        let before = DocumentCore::from_bytes(&data).unwrap();
        let start = thread_full_layouts();
        let mut now = DocumentCore::from_bytes_before_layout(&data).unwrap();
        now.finish_opening();
        assert_eq!(thread_full_layouts() - start, 1, "{path}");
        assert!(pages(&before) == pages(&now), "{path}: pages");
        assert!(decisions(&before) == decisions(&now), "{path}: decisions");
    }
}

#[test]
fn a_font_that_loads_late_gives_the_pages_of_its_widths() {
    let data = bytes(SAMPLES[0]);
    let mut late = DocumentCore::from_bytes_before_layout(&data).unwrap();
    use_browser_widths(&mut late, 1, 31.0);
    late.finish_opening();
    let first = pages(&late);
    use_browser_widths(&mut late, 2, 6.0);

    let mut known = DocumentCore::from_bytes_before_layout(&data).unwrap();
    use_browser_widths(&mut known, 2, 6.0);
    known.finish_opening();
    assert!(pages(&late) == pages(&known));
    assert!(first != pages(&known));
}
