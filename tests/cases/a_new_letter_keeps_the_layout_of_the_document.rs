//! A letter that the document does not have yet gets its width from the browser before its paragraph gets lines. Then
//! the document needs no second layout, and its pages are those of a layout of everything.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::browser_width_counters::thread_full_layouts;
use rhwp::document_core::{CanvasMetricReply, CanvasMetricRequest};
use rhwp::model::control::Control;
use rhwp::paint::profile::RenderProfile;
use rhwp::paint::LayerJsonOptions;
use rhwp::renderer::supplemental_metrics::{MetricBackend, MetricContext};
use rhwp::DocumentCore;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::Arc;

const CONTEXT: MetricContext = MetricContext {
    document_generation: 1,
    font_generation: 1,
    backend: MetricBackend::Canvas2d,
};

/// Paragraphs with text, a table, a table in a cell, a header and a footnote.
fn document() -> DocumentCore {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().unwrap();
    for para in 0..60 {
        let text = format!("가나😀다 라마 ABC {para:02}");
        core.insert_text_native(0, para, 0, &text).unwrap();
        core.split_paragraph_native(0, para, 16, None).unwrap();
    }
    core.create_table_native(0, 3, 0, 3, 3).unwrap();
    for cell in 0..9 {
        core.insert_text_in_cell_native(0, 3, 0, cell, 0, 0, "칸 글")
            .unwrap();
    }
    core.create_table_in_cell_by_path_native(0, 3, &[(0, 4, 0)], 0, 2, 2, None, None, true)
        .unwrap();
    core.create_header_footer_native(0, true, 0).unwrap();
    core.insert_text_in_header_footer_native(0, true, 0, 0, 0, "머리말")
        .unwrap();
    core.insert_footnote_native(0, 8, 2).unwrap();
    core
}

fn reply(requests: &[CanvasMetricRequest]) -> Vec<CanvasMetricReply> {
    (requests.iter())
        .map(|request| CanvasMetricReply {
            key: request.key.clone(),
            cluster: request.cluster.clone(),
            font: request.font.clone(),
            resolved_font: request.font.clone(),
            measured_advance_px: 9.0
                + f64::from(u32::from(request.cluster.chars().next().unwrap()) % 17),
        })
        .collect()
}

/// What the editor does after an edit. The answer is the letters that it had to measure.
fn prepare(core: &mut DocumentCore) -> Vec<String> {
    let batch = core.collect_new_canvas_metric_requests(CONTEXT).unwrap();
    if !batch.requests.is_empty() {
        core.register_canvas_metric_replies(CONTEXT, batch.revision, reply(&batch.requests))
            .unwrap();
    }
    core.select_canvas_metrics(batch.needed > 0).unwrap();
    batch.requests.into_iter().map(|r| r.cluster).collect()
}

/// The number of letters that the engine measured during edits.
fn measure_during_edits(core: &mut DocumentCore) -> Arc<AtomicUsize> {
    let measured = Arc::new(AtomicUsize::new(0));
    let count = measured.clone();
    core.set_canvas_width_source(Some(Box::new(move |requests| {
        count.fetch_add(requests.len(), Relaxed);
        Some(reply(requests))
    })));
    measured
}

fn pages(core: &DocumentCore) -> Vec<String> {
    (0..core.page_count())
        .map(|page| {
            core.get_canvas_page_layer_tree_with_options_native(
                page,
                RenderProfile::Screen,
                LayerJsonOptions::default(),
            )
            .unwrap()
        })
        .collect()
}

type Edit = fn(&mut DocumentCore, &str);
const PLACES: [(&str, Edit); 6] = [
    ("the body", |core, text| {
        core.insert_text_native(0, 20, 3, text).unwrap();
    }),
    ("the body, with the function of the editor", |core, text| {
        core.replace_body_text_local_native(0, 24, 3, 1, text)
            .unwrap();
    }),
    ("a cell", |core, text| {
        core.insert_text_in_cell_native(0, 3, 0, 2, 0, 1, text)
            .unwrap();
    }),
    ("a table in a cell", |core, text| {
        let path = [(0, 4, 0), (0, 1, 0)];
        core.insert_text_in_cell_by_path(0, 3, &path, 0, text)
            .unwrap();
    }),
    ("the header", |core, text| {
        core.insert_text_in_header_footer_native(0, true, 0, 0, 1, text)
            .unwrap();
    }),
    ("a footnote", |core, text| {
        let controls = &core.document().sections[0].paragraphs[8].controls;
        let note = (controls.iter())
            .position(|control| matches!(control, Control::Footnote(_)))
            .unwrap();
        let end = match &controls[note] {
            Control::Footnote(note) => note.paragraphs[0].text.chars().count(),
            _ => unreachable!(),
        };
        core.insert_text_in_footnote_native(0, 8, note, 0, end, text)
            .unwrap();
    }),
];

#[test]
fn a_new_letter_needs_no_layout_of_the_document() {
    let (mut early, mut late) = (document(), document());
    for core in [&mut early, &mut late] {
        prepare(core);
        assert!(core.canvas_metrics_active());
    }
    let measured = measure_during_edits(&mut early);
    for (index, (place, edit)) in PLACES.iter().enumerate() {
        let letter = ["🚀", "🎈", "🌍", "🍎", "🐳", "🌞"][index];
        // The same edit with a letter that has a width shows what the edit itself costs. The first one in a place can
        // cost more.
        let usual = (0..2)
            .map(|_| {
                let start = thread_full_layouts();
                edit(&mut early, "😀");
                prepare(&mut early);
                thread_full_layouts() - start
            })
            .last()
            .unwrap();

        let (start, asked) = (thread_full_layouts(), measured.load(Relaxed));
        edit(&mut early, letter);
        assert!(prepare(&mut early).is_empty(), "{place}: nothing is left");
        assert!(measured.load(Relaxed) > asked, "{place}");
        assert_eq!(thread_full_layouts() - start, usual, "{place}");

        // Without the early width, the document gets a new layout.
        for _ in 0..2 {
            edit(&mut late, "😀");
            prepare(&mut late);
        }
        let start = thread_full_layouts();
        edit(&mut late, letter);
        assert!(!prepare(&mut late).is_empty(), "{place}");
        assert!(thread_full_layouts() - start > usual, "{place}");
        assert!(pages(&early) == pages(&late), "{place}: other pages");
    }
}

#[test]
fn a_cell_shows_if_its_letters_have_widths() {
    let mut core = document();
    prepare(&mut core);
    let covers = |core: &DocumentCore, path: &[(usize, usize, usize)]| {
        core.canvas_metrics_cover_paragraph(CONTEXT, 0, 3, path)
    };
    core.insert_text_in_cell_native(0, 3, 0, 2, 0, 0, "글a😀")
        .unwrap();
    assert!(covers(&core, &[(0, 2, 0)]));
    core.insert_text_in_cell_native(0, 3, 0, 2, 0, 0, "🚀")
        .unwrap();
    assert!(!covers(&core, &[(0, 2, 0)]), "a letter without a width");
    assert!(covers(&core, &[(0, 1, 0)]), "another cell");
    assert!(!covers(&core, &[(0, 4, 0)]), "a cell with a table");
    assert!(covers(&core, &[(0, 4, 0), (0, 1, 0)]), "the table in it");
    assert!(!covers(&core, &[(0, 99, 0)]), "no such cell");
}

#[test]
fn a_letter_that_a_layout_did_without_gets_a_new_layout() {
    let (mut early, mut late) = (document(), document());
    for core in [&mut early, &mut late] {
        prepare(core);
        // The browser cannot answer, so the lines are made without the width.
        core.insert_text_native(0, 20, 0, "🚀").unwrap();
    }
    let measured = measure_during_edits(&mut early);
    for core in [&mut early, &mut late] {
        core.insert_text_native(0, 30, 0, "🚀").unwrap();
    }
    assert_eq!(measured.load(Relaxed), 1);
    let start = thread_full_layouts();
    assert_eq!(prepare(&mut early), ["🚀"]);
    assert!(thread_full_layouts() > start);
    prepare(&mut late);
    assert!(pages(&early) == pages(&late));
}

#[test]
fn wrong_answers_and_another_context_change_nothing() {
    let mut core = document();
    prepare(&mut core);
    core.set_canvas_width_source(Some(Box::new(|requests| {
        let mut replies = reply(requests);
        replies[0].measured_advance_px = f64::NAN;
        Some(replies)
    })));
    core.insert_text_native(0, 20, 0, "🚀").unwrap();
    assert_eq!(prepare(&mut core), ["🚀"]);

    let measured = measure_during_edits(&mut core);
    let next = MetricContext {
        font_generation: 2,
        ..CONTEXT
    };
    core.collect_canvas_metric_requests(next).unwrap();
    core.insert_text_native(0, 20, 0, "🎈").unwrap();
    assert_eq!(
        measured.load(Relaxed),
        0,
        "the fonts are not those of the source"
    );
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

/// A person types at many places. After each letter, the pages are those of a full layout.
#[test]
fn random_letters_give_the_pages_of_a_full_layout() {
    const LETTERS: [&str; 17] = [
        "가",
        "a",
        " ",
        "①",
        "字",
        "🚀",
        "🎈",
        "🌍",
        "※",
        "☎",
        "ᄒᆞᆫ",
        "👩‍🚀",
        "🐳",
        "🍎",
        "🌞",
        "🎁",
        "🎃",
    ];
    for seed in [17, 4711] {
        let (mut early, mut late) = (document(), document());
        for core in [&mut early, &mut late] {
            prepare(core);
        }
        let measured = measure_during_edits(&mut early);
        let mut random = Random(seed);
        let mut layouts = [0, 0];
        for step in 0..60 {
            let text = LETTERS[random.below(LETTERS.len())];
            let (para, place) = (random.below(40) + 9, random.below(9));
            let bold = random.below(4) == 0;
            for (core, layouts) in [&mut early, &mut late].into_iter().zip(&mut layouts) {
                let start = thread_full_layouts();
                match PLACES.get(place) {
                    Some((_, edit)) => edit(core, text),
                    None => drop(core.insert_text_native(0, para, 2, text).unwrap()),
                }
                if bold {
                    core.apply_char_format_native(0, para, 0, 4, r#"{"bold":true}"#)
                        .unwrap();
                }
                prepare(core);
                *layouts += thread_full_layouts() - start;
            }
            assert!(pages(&early) == pages(&late), "seed {seed}, step {step}");
        }
        assert!(measured.load(Relaxed) > 5, "{}", measured.load(Relaxed));
        assert!(layouts[0] < layouts[1], "{layouts:?}");
    }
}
