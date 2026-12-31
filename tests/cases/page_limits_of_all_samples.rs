//! No page of a document in `samples` becomes worse in one of four ways.
//!
//! | Check | What it counts | Limits |
//! | --- | --- | --- |
//! | Lost cell lines | Lines of a cell whose top is below the page. A reader cannot see any part of them. | `overflow_cell_baseline.tsv` |
//! | Off the paper | Objects and lines outside the page, or above it. | `off_canvas_baseline.tsv` |
//! | Below the body | Objects and lines more than 2 px below the body area. | `body_overflow_baseline.tsv` |
//! | Text on text | Visible text on other visible text. A reader can read neither. | `text_overlap_baseline.tsv` |
//!
//! The limits are in `tests/fixtures`. They have the number of cases for each document with one or more.
//! A new case or a larger number fails. A smaller number passes. Then decrease the limit.
//! Repair the cause of a new case. Change a limit only for a case that Hancom's print also has.
//!
//! Each document is opened one time, and each page is made one time. All checks read the same page.
//! Each test has one thread. nextest starts as many tests as the computer has processors.
//!
//! These variables write the numbers of now, one file for each part:
//! `RHWP_OVERFLOW_CELL_DUMP`, `RHWP_OFF_CANVAS_DUMP`, `RHWP_BODY_OVERFLOW_DUMP`, `RHWP_TEXT_OVERLAP_DUMP`.
//! `RHWP_PAGE_LIMITS_TIMES=1` shows the time of each document.
//! To find the place on a page, run `rhwp layout-anomaly DOCUMENT -p PAGE --json`.
//!
//! The comparisons with Hancom's print that permit a limit are in `mydocs/pr/assets`, in the folders
//! `issues7754_7765`, `issue7727`, `issue7766`, `issue7772` and `issue7774`.

#![cfg(not(target_arch = "wasm32"))]

include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/support/deferred_exam_scope.rs"
));
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/support/exam_fixtures.rs"
));
mod retired_exam_baseline_scope {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/support/retired_exam_baseline_scope.rs"
    ));
}
mod deferred_visual_regression_scope {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/support/deferred_visual_regression_scope.rs"
    ));
}

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use rhwp::diagnostics::layout_anomaly::{scan_page, AnomalyOptions, PageAnomalies};
use rhwp::document_core::DocumentCore;
use rhwp::renderer::render_tree::{BoundingBox, RenderLayerInfo, RenderNode, RenderNodeType};

const SAMPLES_ROOT: &str = "samples";

/// More parts than most computers have processors: a long document then stops few others.
const PARTS: usize = 48;

/// The borders of a table are often 1 px below the body, because of rounding.
const BELOW_THE_BODY_PX: f64 = 2.0;

/// `tests/issue_2063.rs` examines this table of more than 50,000 cells.
const HAS_ITS_OWN_TEST: &str = "issue2063_huge_cellbreak_table.hwp";

/// Two copies of a long document outside `samples`. Only the check of text on text reads them.
const SQL_COPIES: [&str; 2] = [
    "mydocs/pr/assets/issue7774/sql-sample10-regressions-20261015/hwp3-sample10-hwp5.hwp",
    "mydocs/pr/assets/issue7774/sql-sample10-regressions-20261015/hwp3-sample10-hwpx.hwpx",
];

/// Hancom 2024 made the print for this document, and its pages agree with it only in the mode of Hancom 2024.
/// The checks of the paper and of text on text use this mode. The other two do not.
const HANCOM_2024_MODE: &str = "table_giant_cell_overfill.hwpx";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Check {
    LostCellLines,
    OffThePaper,
    BelowTheBody,
    TextOnText,
}

const CHECKS: [Check; 4] = [
    Check::LostCellLines,
    Check::OffThePaper,
    Check::BelowTheBody,
    Check::TextOnText,
];

impl Check {
    fn limits(self) -> &'static str {
        match self {
            Check::LostCellLines => "tests/fixtures/overflow_cell_baseline.tsv",
            Check::OffThePaper => "tests/fixtures/off_canvas_baseline.tsv",
            Check::BelowTheBody => "tests/fixtures/body_overflow_baseline.tsv",
            Check::TextOnText => "tests/fixtures/text_overlap_baseline.tsv",
        }
    }

    fn dump_variable(self) -> &'static str {
        match self {
            Check::LostCellLines => "RHWP_OVERFLOW_CELL_DUMP",
            Check::OffThePaper => "RHWP_OFF_CANVAS_DUMP",
            Check::BelowTheBody => "RHWP_BODY_OVERFLOW_DUMP",
            Check::TextOnText => "RHWP_TEXT_OVERLAP_DUMP",
        }
    }

    /// The name of the check in `deferred_visual_regression_inputs.tsv`.
    fn axis(self) -> &'static str {
        match self {
            Check::LostCellLines => "overflow_cell",
            Check::OffThePaper => "off_canvas",
            Check::BelowTheBody => "body",
            Check::TextOnText => "text_overlap",
        }
    }

    /// Documents that the check does not read. Their pages do not agree with Hancom's print.
    fn not_read(self) -> &'static [&'static str] {
        match self {
            Check::LostCellLines | Check::OffThePaper => &["issue6035/cgmp_evaluation_table.hwpx"],
            Check::BelowTheBody => &[
                "issue6035/cgmp_evaluation_table.hwpx",
                "issue3637/press_release_split_cell_nested_table.hwpx",
                "issue6031/3249937_asset_management_rules.hwpx",
                "hwpctl_API_v2.4.hwp",
                "task2097/75544_pii_bunseok.hwpx",
                "issue6023/30269_reform_recommendation.hwp",
                "issue6844/30269-anticorruption-recommendation-toc.hwp",
                "issue6854/70833-electrical-safety-rule-regulatory-analysis.hwp",
                "rowbreak-problem-pages.hwp",
                "issue1949_giant_cell_nested_tables_perf.hwpx",
            ],
            Check::TextOnText => &[
                "issue1921/59043_regulatory_analysis.hwp",
                "issue6035/cgmp_evaluation_table.hwpx",
                "issue1937_rowbreak_footnote_overpagination.hwp",
                "task1749/saved_bounds_cumulative_page_break.hwpx",
            ],
        }
    }

    /// Documents that the check counts, but without a limit.
    ///
    /// Hancom's print also cuts the lines of this document at the edge of the paper.
    /// `issue_7418_host_text_and_split_row_geometry` examines on which page each part is.
    fn has_no_limit(self, name: &str) -> bool {
        self == Check::LostCellLines && name == "task2070/hy_ladder3.hwpx"
    }

    fn reads(self, path: &Path, name: &str) -> bool {
        if SQL_COPIES.iter().any(|copy| path == Path::new(copy)) {
            return self == Check::TextOnText;
        }
        // The check of the cell lines also reads the old examination papers.
        let retired = self != Check::LostCellLines && retired_exam_baseline_scope::is_retired(path);
        !retired
            && !self.not_read().contains(&name)
            && !deferred_visual_regression_scope::is_deferred(path, self.axis())
    }

    fn uses_the_mode_of_hancom_2024(self) -> bool {
        matches!(self, Check::OffThePaper | Check::TextOnText)
    }
}

struct Sample {
    path: PathBuf,
    /// The name in the files of the limits: the path in `samples`.
    name: String,
    checks: Vec<Check>,
}

/// All documents that one check or more reads.
fn samples() -> Vec<Sample> {
    fn walk(folder: &Path, found: &mut Vec<(PathBuf, String)>) {
        for entry in std::fs::read_dir(folder).expect("read the samples") {
            let path = entry.expect("read an entry").path();
            if is_deferred_exam_document(path.to_string_lossy().as_ref()) {
                continue;
            }
            if path.is_dir() {
                walk(&path, found);
            } else if matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("hwp") | Some("hwpx")
            ) {
                let name = path.strip_prefix(SAMPLES_ROOT).expect("a path in samples");
                let name = name.to_string_lossy().replace('\\', "/");
                found.push((path, name));
            }
        }
    }
    let mut found = Vec::new();
    walk(Path::new(SAMPLES_ROOT), &mut found);
    found.extend(SQL_COPIES.map(|copy| {
        let path = PathBuf::from(copy);
        let name = path.file_name().expect("a file name").to_string_lossy();
        (path.clone(), name.into_owned())
    }));
    found
        .into_iter()
        .filter(|(path, name)| name != HAS_ITS_OWN_TEST && !is_deferred_fixture(path))
        .map(|(path, name)| {
            let checks = CHECKS.into_iter().filter(|check| check.reads(&path, &name));
            let checks = checks.collect();
            Sample { path, name, checks }
        })
        .filter(|sample| !sample.checks.is_empty())
        .collect()
}

/// The samples of one part. All parts have approximately the same number of bytes.
fn samples_of_part(part: usize, samples: Vec<Sample>) -> Vec<Sample> {
    let mut samples: Vec<(u64, Sample)> = samples
        .into_iter()
        .map(|sample| {
            let size = std::fs::metadata(&sample.path).map_or(0, |data| data.len());
            (size.max(1), sample)
        })
        .collect();
    samples.sort_by(|a, b| (b.0, &a.1.name).cmp(&(a.0, &b.1.name)));
    let mut sizes = [(0u64, 0usize); PARTS];
    let mut selected = Vec::new();
    for (size, sample) in samples {
        let smallest = (0..PARTS).min_by_key(|&index| sizes[index]).expect("parts");
        sizes[smallest].0 += size;
        sizes[smallest].1 += 1;
        if smallest == part {
            selected.push(sample);
        }
    }
    selected
}

/// The limits of a check. A row is left out if the check does not read its document.
fn limits(check: Check) -> BTreeMap<String, u64> {
    let text = std::fs::read_to_string(check.limits())
        .unwrap_or_else(|error| panic!("{}: {error}", check.limits()));
    text.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| line.rsplit_once('\t').expect("a name and a number"))
        .filter(|(name, _)| !is_deferred_exam_document(name))
        .map(|(name, number)| (name.to_string(), number.parse().expect("a number")))
        .collect()
}

/// The number of cases in all pages of a document, for each check.
///
/// A check has no number if the document does not open. A page that is not made is no case for the first two checks.
/// For the last two, the document then has no number: fewer cases would look like an improvement.
fn count(sample: &Sample) -> BTreeMap<Check, u64> {
    let mut counts = BTreeMap::new();
    let (hancom_2024, usual): (Vec<Check>, Vec<Check>) = sample
        .checks
        .iter()
        .partition(|check| sample.name == HANCOM_2024_MODE && check.uses_the_mode_of_hancom_2024());
    let Ok(bytes) = std::fs::read(&sample.path) else {
        return counts;
    };
    for (checks, mode) in [(usual, false), (hancom_2024, true)] {
        if checks.is_empty() {
            continue;
        }
        let Ok(mut doc) = DocumentCore::from_bytes(&bytes) else {
            continue;
        };
        if mode {
            doc.set_hangul2024_compat(true);
        }
        counts.extend(count_in_pages(&doc, &sample.name, &checks));
    }
    counts
}

fn count_in_pages(doc: &DocumentCore, name: &str, checks: &[Check]) -> BTreeMap<Check, u64> {
    let options = AnomalyOptions::default();
    assert!(options.overflow_tolerance_px <= BELOW_THE_BODY_PX);
    let page_count = doc.page_count();
    match name {
        "issue3837/stored_vpos_rewind_form.hwp" => assert_eq!(page_count, 4),
        "basic/shortcut.hwp" => assert_eq!(page_count, 7),
        _ => {}
    }
    let mut counts: BTreeMap<Check, u64> = checks.iter().map(|&check| (check, 0)).collect();
    // The layout of the document can have counted some lines.
    doc.take_overflow_cell_lines();
    for page in 0..page_count {
        let tree = doc.build_page_render_tree(page);
        let lost_lines = doc.take_overflow_cell_lines();
        let Ok(tree) = tree else {
            counts.remove(&Check::BelowTheBody);
            counts.remove(&Check::TextOnText);
            continue;
        };
        let found = scan_page(page, &tree.root, page_count, &options);
        for (check, count) in &mut counts {
            *count += match check {
                Check::LostCellLines => u64::from(lost_lines),
                Check::OffThePaper => found.off_canvas.len() as u64,
                Check::BelowTheBody => {
                    let below = |bottom: f64| bottom > BELOW_THE_BODY_PX;
                    found
                        .overflow
                        .iter()
                        .filter(|o| below(o.over_bottom))
                        .count() as u64
                }
                Check::TextOnText => text_on_text(name, page, &tree.root, &found),
            };
        }
    }
    counts
}

/// The cases of text on text that Hancom's print does not have.
fn text_on_text(name: &str, page: u32, root: &RenderNode, found: &PageAnomalies) -> u64 {
    match (name, page) {
        ("issue3837/stored_vpos_rewind_form.hwp", 0) => {
            photo_stamps::unintended_overlap_count(root, found)
        }
        ("basic/shortcut.hwp", _) => {
            // The print has the page number behind the text.
            let number = page_number_behind_the_text(root, page);
            let is_number = |path: &str, bbox: &BoundingBox| {
                path.starts_with("Page/MasterPage")
                    && bbox.x >= number.x
                    && bbox.y >= number.y
                    && bbox.x + bbox.width <= number.x + number.width
                    && bbox.y + bbox.height <= number.y + number.height
            };
            let overlaps = found.text_overlap.iter();
            let unintended = overlaps.filter(|overlap| {
                !is_number(&overlap.path_a, &overlap.bbox_a)
                    && !is_number(&overlap.path_b, &overlap.bbox_b)
            });
            unintended.count() as u64
        }
        _ => found.text_overlap.len() as u64,
    }
}

/// The only text of the master page of `basic/shortcut.hwp`: the number of the page, behind the text.
fn page_number_behind_the_text(root: &RenderNode, page: u32) -> BoundingBox {
    fn collect<'a>(
        node: &'a RenderNode,
        in_master: bool,
        inherited: Option<RenderLayerInfo>,
        out: &mut Vec<(&'a RenderNode, Option<RenderLayerInfo>)>,
    ) {
        let in_master = in_master || matches!(node.node_type, RenderNodeType::MasterPage);
        let layer = node.layer.or(inherited);
        if in_master {
            if let RenderNodeType::TextRun(run) = &node.node_type {
                if !run.display_or_text().trim().is_empty() {
                    out.push((node, layer));
                }
            }
        }
        for child in &node.children {
            collect(child, in_master, layer, out);
        }
    }
    let mut visible = Vec::new();
    collect(root, false, None, &mut visible);
    assert_eq!(visible.len(), 1, "the master page shows only the number");
    let (node, layer) = visible[0];
    assert!(
        layer.is_some_and(|layer| layer.master_page),
        "the number is behind the text"
    );
    let RenderNodeType::TextRun(run) = &node.node_type else {
        unreachable!()
    };
    assert!(run.text.trim().is_empty(), "the model has only a space");
    assert_eq!(run.display_or_text(), (page + 1).to_string());
    node.bbox
}

/// In the first page of `issue3837/stored_vpos_rewind_form.hwp`, Hancom's print also has a stamp on the text of each photo
/// field. These two stamps are permitted, and no other text on text.
mod photo_stamps {
    use std::collections::BTreeSet;

    use rhwp::diagnostics::layout_anomaly::{scan_page, AnomalyOptions, PageAnomalies};
    use rhwp::document_core::DocumentCore;
    use rhwp::renderer::render_tree::{BoundingBox, RenderNode, RenderNodeType};

    fn visible_text(node: &RenderNode) -> String {
        let mut text = match &node.node_type {
            RenderNodeType::TextRun(run) => run.display_or_text().to_owned(),
            _ => String::new(),
        };
        for child in &node.children {
            text.push_str(&visible_text(child));
        }
        text
    }

    fn contains_center(owner: &BoundingBox, child: &BoundingBox) -> bool {
        let x = child.x + child.width / 2.0;
        let y = child.y + child.height / 2.0;
        x >= owner.x && x <= owner.x + owner.width && y >= owner.y && y <= owner.y + owner.height
    }

    fn label(node: &RenderNode) -> &'static str {
        match node.node_type {
            RenderNodeType::Page(_) => "Page",
            RenderNodeType::Body { .. } => "Body",
            RenderNodeType::Column(_) => "Column",
            RenderNodeType::Table(_) => "Table",
            RenderNodeType::TableCell(_) => "Cell",
            RenderNodeType::TextLine(_) => "TextLine",
            RenderNodeType::TextRun(_) => "TextRun",
            RenderNodeType::Group(_) => "Group",
            RenderNodeType::Rectangle(_) => "Rect",
            RenderNodeType::Ellipse(_) => "Ellipse",
            RenderNodeType::TextBox => "TextBox",
            _ => "Other",
        }
    }

    fn collect<'a>(node: &'a RenderNode, path: String, out: &mut Vec<(&'a RenderNode, String)>) {
        out.push((node, path.clone()));
        for (index, child) in node.children.iter().enumerate() {
            let segment = if matches!(child.node_type, RenderNodeType::Body { .. }) {
                "Body".to_owned()
            } else {
                format!("{}{index}", label(child))
            };
            collect(child, format!("{path}/{segment}"), out);
        }
    }

    pub fn unintended_overlap_count(root: &RenderNode, page: &PageAnomalies) -> u64 {
        let mut nodes = Vec::new();
        collect(root, "Page".to_owned(), &mut nodes);
        let photos: Vec<_> = nodes
            .iter()
            .filter(|(node, _)| {
                if !matches!(node.node_type, RenderNodeType::TableCell(_)) {
                    return false;
                }
                let text: String = visible_text(node)
                    .chars()
                    .filter(|ch| !ch.is_whitespace())
                    .collect();
                text.contains("탈모상반신사진") && text.contains("2매모두동일원판이어야함")
            })
            .collect();
        assert_eq!(photos.len(), 2, "the page has two photo fields");

        let mut allowed = BTreeSet::new();
        for (photo, photo_path) in photos {
            let stamps: Vec<_> = nodes
                .iter()
                .filter(|(node, _)| {
                    matches!(node.node_type, RenderNodeType::Group(_))
                        && visible_text(node).trim() == "㊞"
                        && node
                            .children
                            .iter()
                            .any(|child| matches!(child.node_type, RenderNodeType::Ellipse(_)))
                        && contains_center(&photo.bbox, &node.bbox)
                })
                .collect();
            assert_eq!(stamps.len(), 1, "each photo field has one round stamp");
            let (stamp, stamp_path) = stamps[0];
            let marks: Vec<_> = nodes
                .iter()
                .filter(|(node, path)| {
                    path.starts_with(&format!("{stamp_path}/"))
                        && matches!(&node.node_type, RenderNodeType::TextRun(run)
                            if run.display_or_text() == "㊞")
                })
                .collect();
            assert_eq!(marks.len(), 1, "the letter of the stamp is shown one time");
            let (mark, mark_path) = marks[0];
            assert!(
                contains_center(&stamp.bbox, &mark.bbox),
                "the letter is in the round stamp"
            );
            for (node, path) in &nodes {
                if path.starts_with(&format!("{photo_path}/"))
                    && matches!(&node.node_type, RenderNodeType::TextRun(run)
                        if matches!(run.display_or_text().trim(), "2" | "매"))
                {
                    allowed.insert((path.clone(), mark_path.clone()));
                    allowed.insert((mark_path.clone(), path.clone()));
                }
            }
        }
        page.text_overlap
            .iter()
            .filter(|overlap| !allowed.contains(&(overlap.path_a.clone(), overlap.path_b.clone())))
            .count() as u64
    }

    fn page() -> RenderNode {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("samples/issue3837/stored_vpos_rewind_form.hwp");
        let core = DocumentCore::from_bytes(&std::fs::read(path).expect("read the document"))
            .expect("open the document");
        assert_eq!(core.page_count(), 4, "the pages of the print");
        core.build_page_render_tree(0)
            .expect("the page with the photo fields")
            .root
    }

    #[test]
    fn the_stamps_on_the_photo_fields_are_permitted() {
        let root = page();
        let anomalies = scan_page(0, &root, 4, &AnomalyOptions::default());
        assert_eq!(unintended_overlap_count(&root, &anomalies), 0);
    }

    #[test]
    fn other_text_on_text_is_found() {
        fn body_text(node: &RenderNode) -> Option<RenderNode> {
            if matches!(&node.node_type, RenderNodeType::TextRun(run)
                if run.display_or_text().contains("응시원서"))
            {
                return Some(node.clone());
            }
            node.children.iter().find_map(body_text)
        }
        let mut root = page();
        let duplicate = body_text(&root).expect("text of the body");
        let body = root
            .children
            .iter_mut()
            .find(|n| matches!(n.node_type, RenderNodeType::Body { .. }))
            .expect("a body");
        // The same text two times at one position.
        body.children.push(duplicate);
        let anomalies = scan_page(0, &root, 4, &AnomalyOptions::default());
        assert!(unintended_overlap_count(&root, &anomalies) > 0);
    }
}

fn check_part(part: usize) {
    let samples = samples();
    let names: BTreeSet<&str> = samples.iter().map(|sample| sample.name.as_str()).collect();
    let limits: BTreeMap<Check, BTreeMap<String, u64>> =
        CHECKS.map(|check| (check, limits(check))).into();
    let mut faults = Vec::new();
    for (check, limits) in &limits {
        for name in limits.keys() {
            let not_read = check.not_read().contains(&name.as_str());
            let path = Path::new(SAMPLES_ROOT).join(name);
            if !not_read && !names.contains(name.as_str()) && check.reads(&path, name) {
                faults.push(format!("{check:?}: {name} has a limit, but no sample"));
            }
        }
    }

    let samples = samples_of_part(part, samples);
    assert!(!samples.is_empty(), "part {part} has no sample");
    let show_times = std::env::var_os("RHWP_PAGE_LIMITS_TIMES").is_some();
    let mut numbers: BTreeMap<Check, BTreeMap<&str, u64>> =
        CHECKS.map(|check| (check, BTreeMap::new())).into();
    for sample in &samples {
        let start = Instant::now();
        let counts = count(sample);
        if show_times {
            let ms = start.elapsed().as_millis();
            eprintln!("time\t{ms}\t{part}\t{}", sample.name);
        }
        for &check in &sample.checks {
            let limit = limits[&check].get(&sample.name);
            let Some(&number) = counts.get(&check) else {
                if limit.is_some() {
                    faults.push(format!("{check:?}: {} has no pages", sample.name));
                }
                continue;
            };
            if number > 0 {
                numbers
                    .get_mut(&check)
                    .unwrap()
                    .insert(&sample.name, number);
            }
            let limit = limit.copied().unwrap_or(0);
            if number > limit && !check.has_no_limit(&sample.name) {
                faults.push(format!(
                    "{check:?}: {} has {number}, and the limit is {limit}",
                    sample.name
                ));
            }
        }
    }

    for (check, numbers) in &numbers {
        let rows: String = numbers
            .iter()
            .map(|(name, number)| format!("{name}\t{number}\n"))
            .collect();
        if let Ok(file) = std::env::var(check.dump_variable()) {
            std::fs::write(format!("{file}.part{part:02}-of{PARTS:02}"), rows).expect("write");
        }
    }
    assert!(
        faults.is_empty(),
        "Pages became worse. Repair the cause, or show that Hancom's print is the same.\n{}",
        faults.join("\n")
    );
}

macro_rules! parts {
    ($($name:ident => $part:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                check_part($part);
            }
        )+

        #[test]
        fn each_part_has_a_test() {
            assert_eq!([$($part),+], std::array::from_fn::<usize, PARTS, _>(|part| part));
        }
    };
}

parts!(
    no_page_is_worse_part_00 => 0,
    no_page_is_worse_part_01 => 1,
    no_page_is_worse_part_02 => 2,
    no_page_is_worse_part_03 => 3,
    no_page_is_worse_part_04 => 4,
    no_page_is_worse_part_05 => 5,
    no_page_is_worse_part_06 => 6,
    no_page_is_worse_part_07 => 7,
    no_page_is_worse_part_08 => 8,
    no_page_is_worse_part_09 => 9,
    no_page_is_worse_part_10 => 10,
    no_page_is_worse_part_11 => 11,
    no_page_is_worse_part_12 => 12,
    no_page_is_worse_part_13 => 13,
    no_page_is_worse_part_14 => 14,
    no_page_is_worse_part_15 => 15,
    no_page_is_worse_part_16 => 16,
    no_page_is_worse_part_17 => 17,
    no_page_is_worse_part_18 => 18,
    no_page_is_worse_part_19 => 19,
    no_page_is_worse_part_20 => 20,
    no_page_is_worse_part_21 => 21,
    no_page_is_worse_part_22 => 22,
    no_page_is_worse_part_23 => 23,
    no_page_is_worse_part_24 => 24,
    no_page_is_worse_part_25 => 25,
    no_page_is_worse_part_26 => 26,
    no_page_is_worse_part_27 => 27,
    no_page_is_worse_part_28 => 28,
    no_page_is_worse_part_29 => 29,
    no_page_is_worse_part_30 => 30,
    no_page_is_worse_part_31 => 31,
    no_page_is_worse_part_32 => 32,
    no_page_is_worse_part_33 => 33,
    no_page_is_worse_part_34 => 34,
    no_page_is_worse_part_35 => 35,
    no_page_is_worse_part_36 => 36,
    no_page_is_worse_part_37 => 37,
    no_page_is_worse_part_38 => 38,
    no_page_is_worse_part_39 => 39,
    no_page_is_worse_part_40 => 40,
    no_page_is_worse_part_41 => 41,
    no_page_is_worse_part_42 => 42,
    no_page_is_worse_part_43 => 43,
    no_page_is_worse_part_44 => 44,
    no_page_is_worse_part_45 => 45,
    no_page_is_worse_part_46 => 46,
    no_page_is_worse_part_47 => 47,
);
