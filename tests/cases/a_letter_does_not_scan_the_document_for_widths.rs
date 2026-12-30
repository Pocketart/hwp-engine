//! After an edit, only the changed paragraphs are scanned for characters that need a width from the browser. The list
//! is always the list of a full scan.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::browser_width_counters::thread_width_paragraphs_scanned;
use rhwp::document_core::{CanvasMetricReply, CanvasMetricRequest};
use rhwp::paint::profile::RenderProfile;
use rhwp::paint::LayerJsonOptions;
use rhwp::renderer::supplemental_metrics::{MetricBackend, MetricContext};
use rhwp::DocumentCore;

const CELL: (usize, usize, usize, usize) = (0, 3, 0, 2);

fn context(fonts: u64) -> MetricContext {
    MetricContext {
        document_generation: 1,
        font_generation: fonts,
        backend: MetricBackend::Canvas2d,
    }
}

/// Paragraphs with text and one table with text in each cell.
fn document() -> DocumentCore {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    for para in 0..12 {
        let text = format!("가나😀다 라마 ABC {para:02}");
        core.insert_text_native(0, para, 0, &text).unwrap();
        core.split_paragraph_native(0, para, 16, None).unwrap();
    }
    core.create_table_native(0, 3, 0, 3, 3).unwrap();
    let at = (0..core.document().sections[0].paragraphs.len())
        .find(|para| {
            let paragraph = &core.document().sections[0].paragraphs[*para];
            (paragraph.controls.iter())
                .any(|c| matches!(c, rhwp::model::control::Control::Table(_)))
        })
        .unwrap();
    assert_eq!(at, CELL.1);
    for cell in 0..9 {
        let text = format!("칸 🎈 글 {cell}");
        core.insert_text_in_cell_native(0, at, CELL.2, cell, 0, 0, &text)
            .unwrap();
    }
    core
}

fn width(request: &CanvasMetricRequest) -> f64 {
    10.0 + f64::from(u32::from(request.cluster.chars().next().unwrap()) % 17)
}

fn reply(requests: &[CanvasMetricRequest]) -> Vec<CanvasMetricReply> {
    (requests.iter())
        .map(|request| CanvasMetricReply {
            key: request.key.clone(),
            cluster: request.cluster.clone(),
            font: request.font.clone(),
            resolved_font: request.font.clone(),
            measured_advance_px: width(request),
        })
        .collect()
}

/// What the editor does after an edit. The numbers are the scanned paragraphs and the characters to measure.
fn prepare(core: &mut DocumentCore, fonts: u64) -> (u64, Vec<String>) {
    let before = thread_width_paragraphs_scanned();
    let batch = core
        .collect_new_canvas_metric_requests(context(fonts))
        .unwrap();
    let scanned = thread_width_paragraphs_scanned() - before;
    if !batch.requests.is_empty() {
        core.register_canvas_metric_replies(context(fonts), batch.revision, reply(&batch.requests))
            .unwrap();
    }
    core.select_canvas_metrics(batch.needed > 0).unwrap();
    let asked = batch.requests.into_iter().map(|r| r.cluster).collect();
    (scanned, asked)
}

#[test]
fn an_edit_scans_only_the_changed_paragraphs() {
    let mut core = document();
    let (all, asked) = prepare(&mut core, 1);
    assert!(all > 20, "{all}");
    assert_eq!(asked.len(), 2);
    assert_eq!(prepare(&mut core, 1), (0, vec![]));

    let (section, para, control, cell) = CELL;
    core.insert_text_in_cell_native(section, para, control, cell, 0, 1, "a")
        .unwrap();
    assert_eq!(prepare(&mut core, 1), (1, vec![]), "a letter in a cell");

    core.split_paragraph_native(0, 8, 4, None).unwrap();
    assert_eq!(prepare(&mut core, 1), (2, vec![]), "Return");

    core.copy_selection_native(0, 5, 1, 5, 4).unwrap();
    core.paste_internal_native(0, 10, 2).unwrap();
    assert_eq!(prepare(&mut core, 1), (1, vec![]), "a short paste");

    let undo = core.save_snapshot_native();
    core.insert_text_native(0, 6, 0, "b").unwrap();
    assert_eq!(prepare(&mut core, 1), (1, vec![]), "a letter");
    core.restore_snapshot_native(undo).unwrap();
    assert_eq!(prepare(&mut core, 1), (1, vec![]), "undo");

    // Only the new character goes to the browser, and the page gets its width.
    let before = core.canvas_metrics_active();
    core.insert_text_in_cell_native(section, para, control, cell, 0, 0, "🚀")
        .unwrap();
    assert!(before && !core.canvas_metrics_cover_body_paragraph(context(2), 0, 0));
    assert_eq!(prepare(&mut core, 1), (1, vec!["🚀".to_string()]));
    let list = core
        .collect_canvas_metric_requests(context(1))
        .unwrap()
        .requests;
    let known: Vec<_> = list.iter().map(|r| r.cluster.as_str()).collect();
    assert_eq!(known.len(), 3);

    // Another font: everything again.
    let (scanned, asked) = prepare(&mut core, 2);
    assert!(scanned > 20, "{scanned}");
    assert_eq!(asked.len(), 3);
}

struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % end.max(1) as u64) as usize
    }
}

const TEXTS: [&str; 10] = [
    "가",
    "a",
    "😀",
    "🚀🎈",
    " 낱말 ",
    "\t",
    "ᄒᆞᆫ",
    "①",
    "字",
    "\u{f012}",
];
const FORMATS: [&str; 5] = [
    r#"{"fontSize":2000}"#,
    r#"{"bold":true}"#,
    r#"{"italic":true}"#,
    r##"{"textColor":"#ff0000"}"##,
    r#"{"superscript":true}"#,
];

/// One edit at random. It can be refused, for example at a place that does not exist.
fn edit(core: &mut DocumentCore, random: &mut Random, saved: &mut Option<u32>) -> bool {
    let paragraphs = &core.document().sections[0].paragraphs;
    let para = random.below(paragraphs.len());
    let length = paragraphs[para].text.chars().count();
    let at = random.below(length + 1);
    let table = paragraphs[para]
        .controls
        .iter()
        .position(|c| matches!(c, rhwp::model::control::Control::Table(_)));
    let text = TEXTS[random.below(TEXTS.len())];
    let format = FORMATS[random.below(FORMATS.len())];
    let cell = random.below(9);
    match (random.below(12), table) {
        (0..=3, Some(control)) => {
            core.insert_text_in_cell_native(0, para, control, cell, 0, 0, text)
        }
        (4, Some(control)) => core.delete_text_in_cell_native(0, para, control, cell, 0, 0, 1),
        (5, Some(control)) => {
            core.split_paragraph_in_cell_native(0, para, control, cell, 0, 1, None)
        }
        (6, Some(control)) => {
            core.apply_char_format_in_cell_native(0, para, control, cell, 0, 0, 2, format)
        }
        (0..=2, None) => core.insert_text_native(0, para, at, text),
        (3 | 4, None) => core.delete_text_native(0, para, at, 1 + random.below(3)),
        (5, None) => core.split_paragraph_native(0, para, at, None),
        (6, None) => core.apply_char_format_native(0, para, at, length, format),
        (7, _) => core.merge_paragraph_native(0, para),
        (8, None) => core
            .copy_selection_native(0, para, 0, para, at)
            .and_then(|_| core.paste_internal_native(0, para, at)),
        (9, None) => core.create_table_native(0, para, at, 3, 3),
        (10, _) => {
            if let Some(old) = saved.replace(core.save_snapshot_native()) {
                core.discard_snapshot_native(old);
            }
            return true;
        }
        _ => match *saved {
            Some(id) => core.restore_snapshot_native(id),
            None => return true,
        },
    }
    .is_ok()
}

/// The second document gets the same edits, but always a full scan.
fn compare(make: impl Fn() -> DocumentCore, seed: u64, edits: usize) {
    let (mut kept, mut full) = (make(), make());
    let (mut one, mut two) = (Random(seed), Random(seed));
    let (mut one_saved, mut two_saved) = (None, None);
    let mut done = 0;
    let mut saved_work = false;
    for step in 0..edits as u64 {
        let ok = edit(&mut kept, &mut one, &mut one_saved);
        assert_eq!(ok, edit(&mut full, &mut two, &mut two_saved), "edit {step}");
        done += usize::from(ok);
        let (few, _) = prepare(&mut kept, 1);
        let (many, _) = prepare(&mut full, step + 2);
        assert!(few <= many, "edit {step}: {few} of {many}");
        saved_work |= few * 4 < many;
        let list = |core: &mut DocumentCore, fonts| {
            let batch = core.collect_canvas_metric_requests(context(fonts)).unwrap();
            core.register_canvas_metric_replies(
                context(fonts),
                batch.revision,
                reply(&batch.requests),
            )
            .unwrap();
            (batch.requests.into_iter())
                .map(|r| (r.key, r.cluster, r.font))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            list(&mut kept, 1),
            list(&mut full, step + 2),
            "edit {step}, seed {seed}"
        );
    }
    assert!(done * 2 > edits && saved_work, "{done} of {edits}");
    assert_eq!(kept.page_count(), full.page_count());
    let page = |core: &DocumentCore| {
        core.get_canvas_page_layer_tree_with_options_native(
            0,
            RenderProfile::Screen,
            LayerJsonOptions::default(),
        )
        .unwrap()
    };
    assert!(page(&kept) == page(&full), "seed {seed}");
}

#[test]
fn random_edits_give_the_list_of_a_full_scan() {
    for seed in [17, 4711, 99_991] {
        compare(document, seed, 120);
    }
}

#[test]
fn random_edits_of_a_form_give_the_list_of_a_full_scan() {
    let bytes = include_bytes!("../fixtures/issue_7076/ship-collision-analysis-form.hwp");
    compare(|| DocumentCore::from_bytes(bytes).unwrap(), 23, 60);
}
