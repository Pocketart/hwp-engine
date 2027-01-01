//! The first edit of a file makes the layout of the full section, and the first edit in a table measures all tables
//! again. `prepare_first_edit` does this work before the edit. It counts work and no time, and it compares each page
//! with a document that did not prepare the edit.
#![cfg(not(target_arch = "wasm32"))]

use rhwp::diagnostics::perf_counters::{thread_tables_measured, WorkCounters};
use rhwp::document_core::CanvasMetricReply;
use rhwp::model::control::Control;
use rhwp::paint::{profile::RenderProfile, LayerJsonOptions};
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::renderer::supplemental_metrics::{MetricBackend, MetricContext};
use rhwp::DocumentCore;

const LONG: &str = "samples/issue10455/cheonan-waste-plan-full-252p.hwp";
const TEXT: &str = "가나다 라마바 사아자 more words ";

fn open(path: &str) -> DocumentCore {
    DocumentCore::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

/// Each box of a page, and each text.
fn boxes(node: &RenderNode, out: &mut String) {
    use std::fmt::Write;
    let b = &node.bbox;
    let kind = std::mem::discriminant(&node.node_type);
    write!(out, "{kind:?} {} {} {} {}", b.x, b.y, b.width, b.height).unwrap();
    if let RenderNodeType::TextRun(run) = &node.node_type {
        out.push_str(&run.text);
    }
    out.push('\n');
    for child in &node.children {
        boxes(child, out);
    }
}

fn pages(doc: &DocumentCore, each: usize) -> Vec<String> {
    (0..doc.page_count())
        .step_by(each)
        .map(|page| {
            if doc.canvas_metrics_active() {
                let (profile, options) = (RenderProfile::Screen, LayerJsonOptions::default());
                return (doc
                    .get_canvas_page_layer_tree_with_options_native(page, profile, options))
                .unwrap();
            }
            let mut out = String::new();
            boxes(&doc.build_page_render_tree(page).unwrap().root, &mut out);
            out
        })
        .collect()
}

/// Returns how many steps there were.
fn prepare(doc: &mut DocumentCore, section: usize, in_table: bool) -> usize {
    let mut steps = 1;
    while doc.prepare_first_edit(section, in_table) {
        steps += 1;
        assert!(steps < 5, "the work has an end");
    }
    steps
}

#[derive(Clone, Copy, Debug)]
enum Place {
    Body(usize, usize),
    Cell(usize, usize, usize, usize),
}

/// The places with text and without an object in it.
fn places(doc: &DocumentCore, in_table: bool) -> Vec<Place> {
    let mut out = Vec::new();
    for (s, section) in doc.document().sections.iter().enumerate() {
        for (p, paragraph) in section.paragraphs.iter().enumerate() {
            if !in_table && paragraph.controls.is_empty() && paragraph.text.chars().count() > 20 {
                out.push(Place::Body(s, p));
            }
            for (c, control) in paragraph.controls.iter().enumerate() {
                let Control::Table(table) = control else {
                    continue;
                };
                let cells = table.cells.iter().enumerate().filter(|_| in_table);
                out.extend(
                    (cells.filter(|(_, cell)| {
                        let first = &cell.paragraphs[0];
                        first.controls.is_empty() && first.text.chars().count() > 3
                    }))
                    .map(|(k, _)| Place::Cell(s, p, c, k)),
                );
            }
        }
    }
    out
}

/// Text that makes a new line, as the editor puts it in.
fn write(doc: &mut DocumentCore, place: Place) {
    let text = TEXT.repeat(3);
    match place {
        Place::Body(section, paragraph) => {
            // This function takes a few letters, as a person types them.
            let letters: Vec<char> = text.chars().collect();
            for (index, part) in letters.chunks(8).enumerate() {
                let part: String = part.iter().collect();
                let at = 1 + index * 8;
                doc.replace_body_text_local_native(section, paragraph, at, 0, &part)
                    .unwrap();
            }
        }
        Place::Cell(section, paragraph, control, cell) => {
            doc.insert_text_in_cell_native_deferred_pagination(
                section, paragraph, control, cell, 0, 1, &text,
            )
            .unwrap();
        }
    }
    doc.flush_deferred_pagination();
}

/// The paragraphs that an edit laid out, and the tables that it measured
fn work(doc: &mut DocumentCore, place: Place) -> (u64, u64) {
    let (before, tables) = (WorkCounters::current(), thread_tables_measured());
    write(doc, place);
    let typeset = WorkCounters::current().since(before).typeset_paragraphs;
    (typeset, thread_tables_measured() - tables)
}

#[test]
fn the_first_edit_of_a_long_report_does_little_work() {
    for in_table in [false, true] {
        let (mut plain, mut ready) = (open(LONG), open(LONG));
        let all = places(&plain, in_table);
        let place = all[all.len() / 2];
        let (Place::Body(section, _) | Place::Cell(section, ..)) = place;

        let (before, generation) = (pages(&ready, 9), ready.page_generation(0));
        let steps = prepare(&mut ready, section, in_table);
        assert_eq!(
            steps,
            2 + usize::from(in_table),
            "short steps, so that a key waits for one only"
        );
        assert_eq!(
            generation,
            ready.page_generation(0),
            "no page needs a new drawing"
        );
        assert!(before == pages(&ready, 9), "the work changes no page");
        assert!(
            plain.export_hwp_native().unwrap() == ready.export_hwp_native().unwrap(),
            "the work changes no saved file"
        );

        let (slow, fast) = (work(&mut plain, place), work(&mut ready, place));
        println!("{place:?}: paragraphs and tables {slow:?}, prepared {fast:?}");
        if in_table {
            assert!(
                slow.1 > 100 && fast.1 * 20 < slow.1,
                "tables: {slow:?}, {fast:?}"
            );
        } else {
            assert!(
                slow.0 > 1000 && fast.0 * 5 < slow.0,
                "paragraphs: {slow:?}, {fast:?}"
            );
        }
        assert!(
            pages(&plain, 1) == pages(&ready, 1),
            "{place:?}: the same pages"
        );
    }
}

/// The editor has a layout with the widths of the browser, and the engine keeps the one with its own widths.
fn open_in_a_browser(path: &str) -> DocumentCore {
    let context = MetricContext {
        document_generation: 1,
        font_generation: 1,
        backend: MetricBackend::Canvas2d,
    };
    let mut doc = open(path);
    let batch = doc.collect_new_canvas_metric_requests(context).unwrap();
    let replies = (batch.requests.iter())
        .map(|request| CanvasMetricReply {
            key: request.key.clone(),
            cluster: request.cluster.clone(),
            font: request.font.clone(),
            resolved_font: request.font.clone(),
            measured_advance_px: 11.0,
        })
        .collect();
    doc.register_canvas_metric_replies(context, batch.revision, replies)
        .unwrap();
    doc.select_canvas_metrics(true).unwrap();
    doc
}

#[test]
fn the_edit_does_not_free_the_layout_for_exports() {
    let (mut plain, mut ready) = (open_in_a_browser(LONG), open_in_a_browser(LONG));
    let all = places(&plain, true);
    let place = all[all.len() / 2];
    let (Place::Body(section, _) | Place::Cell(section, ..)) = place;
    assert!(ready.has_kept_layout());
    let before = pages(&ready, 9);
    prepare(&mut ready, section, true);
    assert!(
        !ready.has_kept_layout(),
        "this work is done before the edit"
    );
    assert!(before == pages(&ready, 9), "the work changes no page");

    let (slow, fast) = (work(&mut plain, place), work(&mut ready, place));
    assert!(
        slow.1 > 100 && fast.1 * 20 < slow.1,
        "tables: {slow:?}, {fast:?}"
    );
    assert!(
        pages(&plain, 1) == pages(&ready, 1),
        "{place:?}: the same pages"
    );
}

/// The work is done at any time between other edits, also for the other kind of edit than the next one.
#[test]
fn prepared_edits_give_the_pages_of_other_edits() {
    let mut random = 0x5eed_2027_u64;
    let mut below = |end: usize| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        (random % end as u64) as usize
    };
    for path in [
        "samples/exam_kor.hwp",
        "samples/2022년 국립국어원 업무계획.hwp",
    ] {
        let (mut plain, mut ready) = (open(path), open(path));
        let kinds = [places(&plain, false), places(&plain, true)];
        let mut history = Vec::new();
        for step in 0..14 {
            for _ in 0..below(3) {
                let (section, in_table) = (below(plain.document().sections.len()), below(2) == 1);
                history.push(format!("prepare {section} {in_table}"));
                prepare(&mut ready, section, in_table);
            }
            // The first edits leave the rules for the saved layout on.
            let kind = &kinds[if step < 4 { 0 } else { below(2) }];
            if kind.is_empty() {
                continue;
            }
            let place = kind[below(kind.len())];
            history.push(format!("{place:?}"));
            write(&mut plain, place);
            write(&mut ready, place);
            assert!(
                pages(&plain, 1) == pages(&ready, 1),
                "{path}: other pages after {history:#?}"
            );
        }
    }
}
