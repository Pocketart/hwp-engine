//! Types a letter in some paragraphs of a document, and looks for lines that move after a save or do not go back.

use std::collections::BTreeMap;

use rhwp::model::control::Control;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;

/// The top of each line and of each table of the body text, in pixels: page, section, paragraph, table or text.
type Tops = BTreeMap<(u32, usize, usize, bool), Vec<f64>>;

/// Positions with a smaller difference are equal.
const NEAR: f64 = 1.0;

fn collect(node: &RenderNode, page: u32, tops: &mut Tops) {
    let (section, para, is_table) = match &node.node_type {
        RenderNodeType::Header | RenderNodeType::Footer | RenderNodeType::MasterPage => return,
        RenderNodeType::FootnoteArea | RenderNodeType::TextBox => return,
        RenderNodeType::Table(table) => (table.section_index, table.para_index, true),
        RenderNodeType::TextRun(run) if !run.text.trim().is_empty() => {
            (run.section_index, run.para_index, false)
        }
        _ => {
            node.children
                .iter()
                .for_each(|child| collect(child, page, tops));
            return;
        }
    };
    if let (Some(section), Some(para)) = (section, para) {
        let lines = tops.entry((page, section, para, is_table)).or_default();
        if lines.iter().all(|line| (line - node.bbox.y).abs() >= NEAR) {
            lines.push(node.bbox.y);
        }
    }
}

fn tops(doc: &DocumentCore) -> Tops {
    let mut tops = Tops::new();
    for page in 0..doc.page_count() {
        collect(
            &doc.build_page_render_tree(page).unwrap().root,
            page,
            &mut tops,
        );
    }
    for lines in tops.values_mut() {
        lines.sort_by(f64::total_cmp);
    }
    tops
}

/// The largest distance in pixels, or the first paragraph that has other lines or is on another page.
fn difference(one: &Tops, other: &Tops) -> Option<String> {
    let mut largest = (0.0, None);
    for key in one.keys().chain(other.keys()) {
        let (Some(a), Some(b)) = (one.get(key), other.get(key)) else {
            return Some(format!(
                "page {} paragraph {}/{} is elsewhere",
                key.0, key.1, key.2
            ));
        };
        if a.len() != b.len() {
            return Some(format!(
                "page {} paragraph {}/{} has other lines",
                key.0, key.1, key.2
            ));
        }
        for (a, b) in a.iter().zip(b) {
            if (a - b).abs() > largest.0 {
                largest = ((a - b).abs(), Some(key));
            }
        }
    }
    let (distance, key) = largest;
    key.filter(|_| distance >= NEAR).map(|key| {
        format!(
            "page {} paragraph {}/{} by {distance:.0}",
            key.0, key.1, key.2
        )
    })
}

/// What a letter in the paragraph `at` moves above it: the paragraphs before it, and its own table.
fn above(opened: &Tops, typed: &Tops, at: (usize, usize)) -> Option<String> {
    let above = |tops: &Tops| -> Tops {
        (tops.iter())
            .filter(|((_, section, para, is_table), _)| {
                (*section, *para) < at || (*section, *para) == at && *is_table
            })
            .map(|(key, lines)| (*key, lines.clone()))
            .collect()
    };
    difference(&above(opened), &above(typed))
}

/// The first paragraph that was above another one before the letter, and is below it after the letter.
fn other_order(opened: &Tops, typed: &Tops) -> Option<String> {
    let first = |tops: &Tops, key| tops.get(key).map(|lines| lines[0]);
    let keys: Vec<_> = opened.keys().collect();
    keys.windows(2).find_map(|pair| {
        let is_above = |tops| Some(first(tops, pair[0])? + NEAR < first(tops, pair[1])?);
        let is_below = |tops| Some(first(tops, pair[0])? > first(tops, pair[1])? + NEAR);
        (pair[0].0 == pair[1].0 && is_above(opened)? && is_below(typed)?)
            .then(|| format!("page {} paragraph {}/{}", pair[0].0, pair[0].1, pair[0].2))
    })
}

/// The first paragraph, paragraphs with only a table above their text, and other ones, evenly over the document.
fn places(doc: &DocumentCore, count: usize) -> Vec<(usize, usize, &'static str)> {
    let (mut hosts, mut others) = (Vec::new(), Vec::new());
    for (s, section) in doc.document().sections.iter().enumerate() {
        for (p, para) in section.paragraphs.iter().enumerate() {
            let has_table = para.controls.iter().any(
                |control| matches!(control, Control::Table(table) if !table.common.treat_as_char),
            );
            if has_table && para.text.trim().is_empty() {
                hosts.push((s, p, "table"));
            } else if (s, p) != (0, 0) {
                others.push((s, p, "text"));
            }
        }
    }
    let mut out = vec![(0, 0, "first")];
    let half = count.saturating_sub(1).div_ceil(2);
    for (list, count) in [(hosts, half), (others, count.saturating_sub(1 + half))] {
        let step = (list.len() / count.max(1)).max(1);
        out.extend(list.into_iter().step_by(step).take(count));
    }
    out.dedup_by_key(|place| (place.0, place.1));
    out
}

pub fn check(name: &str, bytes: &[u8], count: usize, pages: u32, out: &mut Vec<String>) {
    let Ok(mut doc) = DocumentCore::from_bytes(bytes) else {
        return;
    };
    if doc.page_count() > pages {
        return;
    }
    let opened = tops(&doc);
    for (section, para, kind) in places(&doc, count) {
        if doc.insert_text_native(section, para, 0, "가").is_err() {
            continue;
        }
        let typed = tops(&doc);
        let saved = match doc.export_hwp_with_adapter_snapshot() {
            Ok(saved) => tops(&DocumentCore::from_bytes(&saved).unwrap()),
            Err(error) => {
                out.push(format!(
                    "{name}\t{section}/{para}\t{kind}\tno file: {error}"
                ));
                return;
            }
        };
        doc.delete_text_native(section, para, 0, 1).unwrap();
        let undone = difference(&opened, &tops(&doc));
        let order = other_order(&opened, &typed);
        let above = above(&opened, &typed, (section, para));
        let saved = difference(&typed, &saved);
        let text = |found: &Option<String>| found.clone().unwrap_or("same".into());
        out.push(format!(
            "{name}\t{section}/{para}\t{kind}\tsaved: {}\tundo: {}\torder: {}\tabove: {}",
            text(&saved),
            text(&undone),
            text(&order),
            text(&above)
        ));
        // The next letter needs the first document again.
        doc = DocumentCore::from_bytes(bytes).unwrap();
    }
}
