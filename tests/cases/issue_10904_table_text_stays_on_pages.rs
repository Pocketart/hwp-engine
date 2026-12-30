//! 쪽을 넘는 표의 글은 모두 어느 쪽엔가 한 번 놓인다(#10904).
//!
//! 종전에는 끝 행의 일반 칸이 끝나면 그 행에서 닫히는 병합 칸의 남은 글줄을 어느 쪽에도
//! 그리지 않았고, 한 쪽보다 긴 나머지는 본문 아래로 넘쳐 그렸다.
//! 글자가 쪽 밖에 남을 수 있는 경우는 한/글과 같은 셋뿐이다 — 쪽보다 큰 표를 「나누지 않음」이나
//! 「글자처럼 취급」으로 둔 경우와, 「셀 단위로 나눔」인 한 열 표의 첫 칸이 쪽보다 큰 경우다
//! (뒤의 것은 issue_7288_oversized_cellbreak_row.rs 의 한/글 2020 Print).

#![cfg(not(target_arch = "wasm32"))]

use std::collections::BTreeMap;

use rhwp::document_core::DocumentCore;
use rhwp::model::control::Control;
use rhwp::model::document::Document;
use rhwp::model::paragraph::{LineSeg, Paragraph};
use rhwp::model::shape::TextWrap;
use rhwp::model::table::{Table, TablePageBreak};
use rhwp::renderer::render_tree::{BoundingBox, RenderNode, RenderNodeType};
use rhwp::serializer::hwpx::serialize_hwpx;

/// 표 하나. `spans` = (행, 열, 행 병합, 열 병합), `lines` = 칸마다 글줄 수,
/// `nested` = 그 칸 끝에 넣을 표. 칸은 (행, 열)로 가리킨다.
#[derive(Clone)]
struct Spec {
    rows: u16,
    cols: u16,
    spans: Vec<(u16, u16, u16, u16)>,
    lines: BTreeMap<(u16, u16), usize>,
    nested: Vec<((u16, u16), Spec)>,
    page_break: TablePageBreak,
    treat_as_char: bool,
    /// 한 문단에 넣을 글줄 수.
    lines_per_paragraph: usize,
    /// 쪽 영역 안으로 제한.
    flow_with_text: bool,
}

impl Spec {
    fn new(rows: u16, cols: u16) -> Self {
        Self {
            rows,
            cols,
            spans: Vec::new(),
            lines: BTreeMap::new(),
            nested: Vec::new(),
            page_break: TablePageBreak::RowBreak,
            treat_as_char: false,
            lines_per_paragraph: 1,
            flow_with_text: false,
        }
    }
}

fn blank() -> DocumentCore {
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native().expect("빈 문서");
    core
}

/// 표를 가진 문단을 만든다. 표지 `L0001` 은 문서 차례대로 붙인다.
fn table_paragraph(spec: &Spec, next: &mut usize) -> Paragraph {
    let mut core = blank();
    core.create_table_native(0, 0, 0, spec.rows, spec.cols)
        .expect("표");
    let at = core.document().sections[0]
        .paragraphs
        .iter()
        .position(|para| matches!(para.controls.first(), Some(Control::Table(_))))
        .or_else(|| {
            core.document().sections[0]
                .paragraphs
                .iter()
                .position(|para| para.controls.iter().any(|c| matches!(c, Control::Table(_))))
        })
        .expect("표 문단");
    let control = core.document().sections[0].paragraphs[at]
        .controls
        .iter()
        .position(|c| matches!(c, Control::Table(_)))
        .unwrap();
    for &(row, col, rows, cols) in &spec.spans {
        core.merge_table_cells_native(0, at, control, row, col, row + rows - 1, col + cols - 1)
            .expect("병합");
    }
    let mut para = core.document().sections[0].paragraphs[at].clone();
    let Some(Control::Table(table)) = para.controls.get_mut(control) else {
        unreachable!();
    };
    fill(table, spec, next);
    if control > 0 {
        // 구역 정의는 문서의 첫 문단이 이미 갖고 있다.
        let table = para.controls.remove(control);
        let mut host = core.document().sections[0].paragraphs[at].clone();
        host.controls = vec![table];
        return host;
    }
    para
}

fn fill(table: &mut Table, spec: &Spec, next: &mut usize) {
    table.page_break = spec.page_break;
    table.common.treat_as_char = spec.treat_as_char;
    table.common.flow_with_text = spec.flow_with_text;
    table.raw_ctrl_data.clear();
    for cell in &mut table.cells {
        let at = (cell.row, cell.col);
        let template = cell.paragraphs[0].clone();
        let count = spec.lines.get(&at).copied().unwrap_or(1);
        cell.paragraphs = (0..count)
            .collect::<Vec<_>>()
            .chunks(spec.lines_per_paragraph)
            .map(|chunk| {
                let mut para = template.clone();
                let text = chunk
                    .iter()
                    .map(|_| {
                        *next += 1;
                        format!("L{:04}", *next)
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                para.insert_text_at(0, &text);
                para.line_segs.clear();
                para
            })
            .collect();
        for (_, inner) in spec.nested.iter().filter(|(owner, _)| *owner == at) {
            cell.paragraphs.push(table_paragraph(inner, next));
        }
        if cell.paragraphs.is_empty() {
            cell.paragraphs.push(template);
        }
    }
}

/// 표 앞에 `before` 줄, 뒤에 한 줄을 둔 문서와 표지 수.
fn document(spec: &Spec, before: usize) -> (DocumentCore, usize) {
    let mut core = blank();
    let mut next = 0;
    let mut document: Document = core.document().clone();
    let line = |next: &mut usize| {
        *next += 1;
        let mut para = Paragraph::new_empty();
        para.insert_text_at(0, &format!("L{:04}", *next));
        para
    };
    let paragraphs = &mut document.sections[0].paragraphs;
    for _ in 0..before {
        paragraphs.push(line(&mut next));
    }
    paragraphs.push(table_paragraph(spec, &mut next));
    paragraphs.push(line(&mut next));
    core.set_document(document);
    (core, next)
}

/// 쪽마다 보이는 표지. 줄의 아래 끝이 종이나 자기 칸 상자를 넘으면 보이지 않는 것으로 센다.
fn shown(core: &DocumentCore) -> Vec<Vec<usize>> {
    fn walk(node: &RenderNode, clip: Option<BoundingBox>, paper: f64, out: &mut Vec<usize>) {
        let mut clip = clip;
        match &node.node_type {
            RenderNodeType::TableCell(cell) if cell.clip => {
                let own = node.bbox;
                clip = Some(match clip {
                    Some(outer) => {
                        let top = own.y.max(outer.y);
                        BoundingBox {
                            y: top,
                            height: (own.y + own.height).min(outer.y + outer.height) - top,
                            ..own
                        }
                    }
                    None => own,
                });
            }
            RenderNodeType::TextRun(run) => {
                let baseline = node.bbox.y + run.baseline;
                let hidden = baseline > paper
                    || clip.is_some_and(|clip| {
                        baseline > clip.y + clip.height + 1.0 || baseline < clip.y
                    });
                if !hidden {
                    out.extend(
                        run.text
                            .split('L')
                            .skip(1)
                            .filter_map(|mark| mark.get(..4)?.parse::<usize>().ok()),
                    );
                }
            }
            _ => {}
        }
        for child in &node.children {
            walk(child, clip, paper, out);
        }
    }
    (0..core.page_count())
        .map(|page| {
            let tree = core.build_page_render_tree(page).expect("렌더 트리");
            let mut out = Vec::new();
            // 본문 아래로 넘친 줄은 종이 안에 있어도 제자리가 아니다.
            let page_def = &core.document().sections[0].section_def.page_def;
            let bottom = tree.root.bbox.height
                - rhwp::renderer::hwpunit_to_px(
                    page_def.margin_bottom as i32,
                    rhwp::renderer::DEFAULT_DPI,
                );
            walk(&tree.root, None, bottom, &mut out);
            out
        })
        .collect()
}

/// 문단들과 그 안의 표에 든 표지.
fn marks_in(paragraphs: &[Paragraph], out: &mut Vec<usize>) {
    for para in paragraphs {
        out.extend(
            para.text
                .split('L')
                .skip(1)
                .filter_map(|mark| mark.get(..4)?.parse::<usize>().ok()),
        );
        for control in &para.controls {
            if let Control::Table(table) = control {
                for cell in &table.cells {
                    marks_in(&cell.paragraphs, out);
                }
            }
        }
    }
}

/// 한/글도 쪽 밖에 남길 수 있는 표지.
fn may_stay_outside(core: &DocumentCore, before: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let table = core.document().sections[0]
        .paragraphs
        .iter()
        .flat_map(|para| &para.controls)
        .find_map(|control| match control {
            Control::Table(table) => Some(table),
            _ => None,
        })
        .expect("표");
    if table.common.treat_as_char || table.page_break == TablePageBreak::None {
        for cell in &table.cells {
            marks_in(&cell.paragraphs, &mut out);
        }
        // 쪽보다 작은 표는 새 쪽에 통째로 들어간다.
        if out.len() < 20 {
            out.clear();
        }
    } else if table.page_break == TablePageBreak::CellBreak && table.col_count == 1 {
        marks_in(&table.cells[0].paragraphs, &mut out);
    }
    debug_assert!(out.iter().all(|&mark| mark > before));
    out
}

/// 어느 쪽에도 보이지 않는 표지, 두 쪽에 보이는 표지, 쪽마다의 수. 한/글도 쪽 밖에 남기는
/// 표지는 세지 않는다.
fn misplaced(spec: &Spec, before: usize) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
    let (core, marks) = document(spec, before);
    misplaced_in(&core, marks, before)
}

fn misplaced_in(
    core: &DocumentCore,
    marks: usize,
    before: usize,
) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
    let pages = shown(core);
    let mut count = vec![0usize; marks + 1];
    for mark in pages.iter().flatten() {
        count[*mark] += 1;
    }
    let outside = may_stay_outside(core, before);
    (
        (1..=marks)
            .filter(|mark| count[*mark] == 0 && !outside.contains(mark))
            .collect(),
        (1..=marks).filter(|&mark| count[mark] > 1).collect(),
        pages.iter().map(Vec::len).collect(),
    )
}

/// 표지가 모두 한 번씩만 보이는지 검사하고 쪽마다의 수를 돌려준다.
fn assert_all_shown(name: &str, spec: &Spec, before: usize) -> Vec<usize> {
    let (missing, twice, per_page) = misplaced(spec, before);
    assert!(
        missing.is_empty() && twice.is_empty(),
        "{name}: 글줄 가운데 보이지 않음 {missing:?}, 두 번 {twice:?} (쪽마다 {per_page:?})"
    );
    per_page
}

/// 병합 칸이 끝 행에서 닫힐 때.
fn merged(rows: u16, lines: usize) -> Spec {
    let mut spec = Spec::new(rows, 2);
    spec.spans.push((0, 0, rows, 1));
    spec.lines.insert((0, 0), lines);
    spec
}

#[test]
fn merged_cell_at_the_end_of_a_table_continues_on_the_next_page() {
    for lines in [12, 20, 44, 70, 130] {
        for before in [0, 30, 40] {
            assert_all_shown(
                &format!("병합 칸 {lines}줄, 앞 {before}줄"),
                &merged(3, lines),
                before,
            );
        }
    }
}

#[test]
fn merged_cell_inside_a_table_continues_before_the_rows_below_it() {
    for lines in [20, 70, 130] {
        let mut spec = merged(3, lines);
        spec.rows = 6;
        assert_all_shown(&format!("가운데 병합 칸 {lines}줄"), &spec, 30);
    }
}

/// 병합 칸 옆의 행에 줄이 여럿이면 행 안에서 나누는 길로 간다. 그 길도 일반 칸이 끝난 뒤
/// 쪽보다 긴 나머지를 이어야 한다.
#[test]
fn merged_cell_beside_rows_of_several_lines_continues_on_every_page() {
    for rows in [2, 3] {
        for above in [1, 5, 47] {
            for below in [2, 41, 90] {
                for lines in [95, 175] {
                    let mut spec = merged(2, lines);
                    spec.rows = rows;
                    spec.lines.insert((0, 1), above);
                    spec.lines.insert((1, 1), below);
                    let name = format!("{rows}행, 옆 {above}줄과 {below}줄, 병합 {lines}줄");
                    assert_all_shown(&name, &spec, 0);
                }
            }
        }
    }
}

#[test]
fn two_long_merged_cells_side_by_side_both_continue() {
    let mut spec = Spec::new(3, 3);
    spec.spans = vec![(0, 0, 3, 1), (0, 1, 3, 1)];
    spec.lines.insert((0, 0), 100);
    spec.lines.insert((0, 1), 60);
    assert_all_shown("나란한 병합 칸", &spec, 25);
}

/// 병합 칸 옆 행이 한 쪽보다 긴 안쪽 표를 품으면 그 표의 글줄에서 쪽을 나눈다.
#[test]
fn a_row_beside_a_merged_cell_is_split_inside_its_inner_table() {
    for lines in [44, 50, 95, 130] {
        let mut inner = Spec::new(1, 1);
        inner.lines.insert((0, 0), lines);
        let mut spec = Spec::new(2, 2);
        spec.spans.push((0, 0, 2, 1));
        spec.lines.insert((1, 1), 0);
        spec.nested.push(((1, 1), inner));
        assert_all_shown(&format!("안쪽 표 {lines}줄"), &spec, 0);
    }
}

/// 한 쪽보다 높은 행은 칸이 한 줄짜리 표만 품어도 그 표의 글줄에서 나눈다.
#[test]
fn a_row_higher_than_a_page_is_split_inside_the_table_that_fills_it() {
    for flow_with_text in [false, true] {
        for lines in [47, 60] {
            let mut inner = Spec::new(1, 2);
            inner.lines.insert((0, 1), lines);
            inner.flow_with_text = flow_with_text;
            let mut spec = Spec::new(2, 1);
            spec.lines = BTreeMap::from([((0, 0), 0), ((1, 0), 0)]);
            spec.nested.push(((1, 0), inner));
            assert_all_shown(&format!("{lines}줄 {flow_with_text}"), &spec, 0);
        }
    }
}

/// 안쪽 표의 행도 한 쪽보다 높으면 병합 칸이 걸쳐 있어도 줄에서 나눈다.
#[test]
fn a_row_of_an_inner_table_higher_than_a_page_is_split_beside_a_merged_cell() {
    let mut inner = Spec::new(2, 2);
    inner.spans.push((0, 1, 2, 1));
    inner.lines = BTreeMap::from([((0, 0), 50), ((0, 1), 1), ((1, 0), 1)]);
    let mut spec = Spec::new(1, 1);
    spec.nested.push(((0, 0), inner));
    assert_all_shown("병합 칸 옆의 50줄", &spec, 0);
}

/// 병합 칸으로 묶인 세 행 이하는 「셀 단위로 나눔」에서 한 덩이다. 칸 하나하나는 쪽에 들어가도
/// 행을 쌓으면 쪽보다 높을 때, 종전에는 덩이를 통째로 놓아 끝 행의 글이 본문 아래로 나갔다.
#[test]
fn rows_joined_by_a_merged_cell_and_higher_than_a_page_together_are_split() {
    for (first, second) in [(4, 41), (20, 30), (41, 4)] {
        let mut spec = Spec::new(2, 2);
        spec.page_break = TablePageBreak::CellBreak;
        spec.spans.push((0, 0, 2, 1));
        spec.lines.insert((0, 1), first);
        spec.lines.insert((1, 1), second);
        assert_all_shown(&format!("{first}줄 행과 {second}줄 행"), &spec, 0);
    }
}

/// 위의 덩이에서 둘째 행 혼자 한 쪽보다 길 때. 종전에는 그 칸을 덩이 위에서부터 한 쪽만큼 잘라,
/// 첫 행의 높이만큼 본문 아래로 나갔다.
#[test]
fn a_long_row_joined_to_the_row_above_it_is_cut_at_the_edge_of_the_page() {
    for page_break in [TablePageBreak::RowBreak, TablePageBreak::CellBreak] {
        for lines in [41, 60, 95] {
            let boxed = |lines: usize| {
                let mut inner = Spec::new(1, 1);
                inner.lines.insert((0, 0), lines);
                inner.flow_with_text = true;
                inner
            };
            let mut spec = Spec::new(2, 2);
            spec.page_break = page_break;
            spec.spans.push((0, 1, 2, 1));
            spec.lines.insert((0, 0), 15);
            spec.lines.insert((0, 1), 12);
            spec.lines.insert((1, 0), 0);
            spec.nested.push(((0, 1), boxed(20)));
            spec.nested.push(((1, 0), boxed(lines)));
            assert_all_shown(&format!("{page_break:?}, 둘째 행 {lines}줄"), &spec, 0);
        }
    }
}

/// 모든 칸이 병합 칸인 행을 품은 덩이. 그 행만의 칸이 없어 첫 조각에서 높이가 0 이 되고, 종전에는
/// 그 행에 걸친 칸의 글을 소비만 하고 어느 쪽에도 그리지 않았다.
#[test]
fn a_row_of_merged_cells_only_keeps_its_height_where_the_page_cuts_it() {
    // (첫 열의 병합, 둘째 열의 병합, 칸마다의 글줄)
    for (left, right, lines) in [
        ((0, 3), (0, 2), [((0, 0), 1), ((0, 1), 1), ((2, 1), 42)]),
        ((0, 3), (1, 2), [((0, 0), 1), ((0, 1), 1), ((1, 1), 42)]),
        ((0, 2), (0, 3), [((0, 0), 1), ((0, 1), 1), ((2, 0), 46)]),
        ((0, 2), (1, 2), [((0, 0), 42), ((0, 1), 1), ((1, 1), 5)]),
        ((1, 2), (0, 2), [((0, 0), 5), ((0, 1), 5), ((1, 0), 42)]),
    ] {
        let mut spec = Spec::new(3, 2);
        spec.page_break = TablePageBreak::CellBreak;
        spec.spans.push((left.0, 0, left.1, 1));
        spec.spans.push((right.0, 1, right.1, 1));
        spec.lines.extend(lines);
        assert_all_shown(&format!("{left:?} 옆의 {right:?}"), &spec, 0);
    }
}

/// 「셀 단위로 나눔」 덩이가 쪽 중간에서 시작해도 끝은 쪽 끝이다.
#[test]
fn a_group_of_joined_rows_that_starts_inside_a_page_is_cut_at_its_edge() {
    let mut spec = Spec::new(3, 2);
    spec.page_break = TablePageBreak::CellBreak;
    spec.spans.push((1, 1, 2, 1));
    spec.lines.insert((1, 0), 5);
    spec.lines.insert((2, 0), 44);
    assert_all_shown("둘째 행에서 시작하는 덩이", &spec, 0);
}

/// 저장 줄이 없는 HWPX 의 한 칸 안쪽 표. 종전에는 부모가 픽셀 높이로 다시 나누어, 쪽을 넘을 때마다
/// 경계의 한 줄이 어느 쪽에도 없었다.
#[test]
fn an_opened_inner_table_without_stored_lines_keeps_the_line_at_each_page_border() {
    for lines in [41, 47, 80, 95] {
        let mut inner = Spec::new(1, 1);
        inner.lines.insert((0, 0), lines);
        inner.flow_with_text = true;
        let mut spec = Spec::new(1, 1);
        spec.nested.push(((0, 0), inner));
        let (core, marks) = document(&spec, 0);
        let opened = saved_and_opened(&core, true);
        let (missing, repeated, pages) = misplaced_in(&opened, marks, 0);
        assert!(
            missing.is_empty() && repeated.is_empty(),
            "{lines}줄: 보이지 않음 {missing:?}, 두 번 {repeated:?} (쪽마다 {pages:?})"
        );
    }
}

/// 반복 가능한 난수(xorshift64*).
struct Random(u64);

impl Random {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % bound
    }

    fn table(&mut self, depth: usize) -> Spec {
        let rows = 1 + self.below(6);
        let cols = 1 + self.below(3);
        let mut spec = Spec::new(rows as u16, cols as u16);
        spec.lines_per_paragraph = [1, 1, 3, 200][self.below(4)];
        // 병합은 서로 겹치지 않게 열마다 고른다.
        let mut covered = Vec::new();
        for col in 0..cols {
            let mut row = 0;
            while row < rows {
                let span = 1 + self.below(rows - row);
                if span > 1 && span < rows.max(2) + 1 && self.below(3) == 0 && cols > 1 {
                    spec.spans.push((row as u16, col as u16, span as u16, 1));
                    covered.extend((row + 1..row + span).map(|r| (r, col)));
                    row += span;
                } else {
                    row += 1;
                }
            }
        }
        for row in 0..rows {
            for col in 0..cols {
                if covered.contains(&(row, col)) {
                    continue;
                }
                let lines = match self.below(8) {
                    0 => 40 + self.below(80),
                    1 | 2 => 5 + self.below(25),
                    3 => 0,
                    _ => 1 + self.below(3),
                };
                spec.lines.insert((row as u16, col as u16), lines);
                if depth > 0 && self.below(8) == 0 {
                    spec.nested
                        .push(((row as u16, col as u16), self.table(depth - 1)));
                }
            }
        }
        spec
    }
}

fn set_inner_flow(spec: &mut Spec, flow_with_text: bool) {
    for (_, inner) in &mut spec.nested {
        inner.flow_with_text = flow_with_text;
        set_inner_flow(inner, flow_with_text);
    }
}

/// 쪽 영역 안으로 제한하지 않은 안쪽 표도 쪽마다 들어가는 만큼 줄을 싣는다.
#[test]
fn an_inner_table_that_is_not_kept_inside_the_page_fills_each_page() {
    let mut inner = Spec::new(1, 1);
    inner.lines.insert((0, 0), 47);
    let mut spec = Spec::new(1, 1);
    spec.lines.insert((0, 0), 2);
    spec.nested.push(((0, 0), inner));
    set_inner_flow(&mut spec, false);
    let pages = assert_all_shown("제한하지 않은 안쪽 표", &spec, 0);
    assert!(pages.len() <= 2, "쪽마다 {pages:?}");
}

/// 씨앗 하나가 정하는 표와 그 앞의 줄 수.
fn seeded(seed: u64) -> (Spec, usize) {
    let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut spec = random.table(1);
    // 쪽보다 긴 병합 칸을 품은 안쪽 표는 아직 나머지 줄을 잇지 못한다.
    // Each third document has inline nested tables, as the editor makes them.
    for (_, inner) in &mut spec.nested {
        inner.spans.clear();
        inner.treat_as_char = seed.is_multiple_of(3);
    }
    match random.below(8) {
        0 => spec.page_break = TablePageBreak::None,
        1 => spec.treat_as_char = true,
        2..=4 => spec.page_break = TablePageBreak::CellBreak,
        _ => {}
    }
    if spec.page_break == TablePageBreak::CellBreak {
        // 셀 단위로 나눈 행이 품은 표가 쪽보다 길 때 한/글이 어떻게 하는지는 확인한 자료가 없다.
        spec.nested.clear();
    }
    // 한/글은 칸 안의 표를 쪽 영역 안으로 제한하고, 이 엔진이 만드는 표는 제한하지 않는다.
    set_inner_flow(&mut spec, seed.is_multiple_of(2));
    let before = random.below(48);
    (spec, before)
}

/// 병합·중첩·긴 칸과 「쪽 경계에서」 세 값을 섞은 표. 메모리에서 만든 문서와 HWPX 로 저장하고 다시
/// 연 문서를 모두 본다 — 조판 규칙이 다르다. `RHWP_RANDOM_TABLES=시작..끝` 으로 더 돌린다.
/// 여러 칸인 안쪽 표가 쪽을 넘을 때 경계의 줄이 두 쪽에 나오는 것은 여기서 보지 않는다.
#[test]
fn random_tables_keep_every_line_on_a_page() {
    let (from, to) = std::env::var("RHWP_RANDOM_TABLES")
        .ok()
        .and_then(|range| {
            let (from, to) = range.split_once("..")?;
            Some((from.parse().ok()?, to.parse().ok()?))
        })
        .unwrap_or((1u64, 41));
    let failed: Vec<_> = (from..to)
        .flat_map(|seed| [(seed, false), (seed, true)])
        .filter_map(|(seed, opened)| {
            let name = format!("표 {seed}{}", if opened { "(다시 연 것)" } else { "" });
            let checked = std::panic::catch_unwind(|| {
                let (spec, before) = seeded(seed);
                let (core, marks) = document(&spec, before);
                if opened {
                    misplaced_in(&saved_and_opened(&core, true), marks, before)
                } else {
                    misplaced_in(&core, marks, before)
                }
            });
            match checked {
                Ok((missing, _, _)) if missing.is_empty() => None,
                Ok((missing, _, pages)) => Some(format!(
                    "{name}: 보이지 않음 {missing:?} (쪽마다 {pages:?})"
                )),
                Err(_) => Some(format!("{name}: 멈춤")),
            }
        })
        .collect();
    assert!(
        failed.is_empty(),
        "표 {}개 가운데 {}개\n{}",
        to - from,
        failed.len(),
        failed.join("\n")
    );
}

/// 한 칸짜리 긴 표의 내용. 저장 줄 자리는 한/글이 적는 방식대로 매긴다.
enum Block {
    /// 글줄 하나.
    Line,
    /// 문단 아래 간격이 있는 글줄.
    Spaced,
    /// 빈 문단.
    Empty,
    /// 글자처럼 취급한 상자(표지 하나를 품은 1×1 표). 높이는 HWPUNIT. 문단 위 간격이 있다.
    InlineTable(i32),
    /// 글자처럼 취급한 사각형. 높이는 HWPUNIT.
    InlineShape(i32),
    /// 바깥 여백이 없는 자리차지 1×1 표. 글줄 수만큼 쪽을 넘긴다.
    SplitTable(usize),
    /// 바깥 여백이 없는 자리차지 표. 한 줄짜리 행의 수만큼 쪽을 넘긴다.
    SplitRows(usize),
}

const LINE_HEIGHT: i32 = 1000;
const LINE_SPACING: i32 = 600;
/// `InlineTable` 문단의 위 간격과 `Spaced`·`SplitTable`·`SplitRows` 문단의 아래 간격.
const PARAGRAPH_SPACING: i32 = 200;

fn stored_line(vertical_pos: i32, line_height: i32) -> LineSeg {
    LineSeg {
        text_start: 0,
        vertical_pos,
        line_height,
        text_height: line_height,
        baseline_distance: line_height * 85 / 100,
        line_spacing: LINE_SPACING,
        column_start: 0,
        segment_width: 41000,
        tag: 0x0006_0000,
    }
}

fn without_outer_margins(table: &mut Table) {
    table.raw_ctrl_data.clear();
    table.outer_margin_top = 0;
    table.outer_margin_bottom = 0;
    table.common.margin.top = 0;
    table.common.margin.bottom = 0;
    table.common.vertical_offset = 0;
}

fn first_table(document: &mut Document) -> &mut Table {
    document.sections[0]
        .paragraphs
        .iter_mut()
        .flat_map(|para| &mut para.controls)
        .find_map(|control| match control {
            Control::Table(table) => Some(table),
            _ => None,
        })
        .expect("표 컨트롤")
}

/// 본문에서 표 칸의 위아래 안 여백을 뺀 높이(HWPUNIT). 첫 쪽에는 표 앞의 빈 줄이 하나 더 있다.
fn cell_budget() -> i32 {
    let mut core = blank();
    core.create_table_native(0, 0, 0, 1, 1).expect("표");
    let mut document = core.document().clone();
    let page = document.sections[0].section_def.page_def.clone();
    let table = first_table(&mut document);
    (page.height - page.margin_top - page.margin_bottom - page.margin_header - page.margin_footer)
        as i32
        - i32::from(table.padding.top)
        - i32::from(table.padding.bottom)
}

/// 저장 줄 자리를 가진 1×1 표를 HWPX 로 저장했다가 다시 연 문서와, 저장 자리가 말하는 쪽마다의 표지.
/// `offset` 은 표가 문단에서 내려앉은 거리(HWPUNIT)다.
fn stored_long_cell(blocks: &[Block], offset: i32, hwpx: bool) -> (DocumentCore, Vec<Vec<usize>>) {
    let mut core = blank();
    core.create_table_native(0, 0, 0, 1, 1).expect("표");
    let mut document: Document = core.document().clone();
    let mut next = 0;
    let budget = cell_budget();
    let table = first_table(&mut document);
    let plain_shape = table.cells[0].paragraphs[0].para_shape_id;
    table.page_break = TablePageBreak::RowBreak;
    table.common.treat_as_char = false;
    without_outer_margins(table);
    table.common.text_wrap = TextWrap::TopAndBottom;
    table.common.vertical_offset = offset as u32;
    let padding = i32::from(table.padding.top) + i32::from(table.padding.bottom);
    let template = table.cells[0].paragraphs[0].clone();
    let mut style = document.doc_info.para_shapes[usize::from(plain_shape)].clone();
    style.raw_data = None;
    // 문단 모양은 간격을 두 배로 적는다.
    style.spacing_after = PARAGRAPH_SPACING * 2;
    document.doc_info.para_shapes.push(style.clone());
    let spaced_shape = (document.doc_info.para_shapes.len() - 1) as u16;
    style.spacing_after = 0;
    style.spacing_before = PARAGRAPH_SPACING * 2;
    document.doc_info.para_shapes.push(style);
    let boxed_shape = spaced_shape + 1;
    let mut paragraphs = Vec::new();
    let mut pages = vec![Vec::new()];
    let mut y = 0;
    let mut room = budget - LINE_HEIGHT - LINE_SPACING - offset;
    let mut opening = 0;
    for block in blocks {
        let line = |next: &mut usize| {
            *next += 1;
            let mut para = template.clone();
            para.insert_text_at(0, &format!("L{next:04}"));
            para
        };
        let mut para_shape = plain_shape;
        let (mut para, height, mark) = match block {
            Block::Line => (line(&mut next), LINE_HEIGHT, Some(next)),
            Block::Spaced => {
                para_shape = spaced_shape;
                (line(&mut next), LINE_HEIGHT, Some(next))
            }
            Block::Empty => (template.clone(), LINE_HEIGHT, None),
            Block::InlineTable(height) => {
                let mut spec = Spec::new(1, 1);
                spec.treat_as_char = true;
                let mut para = table_paragraph(&spec, &mut next);
                let Some(Control::Table(inner)) = para.controls.first_mut() else {
                    unreachable!();
                };
                without_outer_margins(inner);
                para_shape = boxed_shape;
                inner.common.height = *height as u32;
                inner.cells[0].height = *height as u32;
                for line in &mut inner.cells[0].paragraphs {
                    line.line_segs = vec![stored_line(0, LINE_HEIGHT)];
                }
                (para, *height, Some(next))
            }
            Block::InlineShape(height) => {
                let mut core = blank();
                core.create_shape_control_native(
                    0,
                    0,
                    0,
                    20000,
                    *height as u32,
                    0,
                    0,
                    true,
                    "TopAndBottom",
                    "rectangle",
                    false,
                    false,
                    &[],
                )
                .expect("사각형");
                let mut para = core.document().sections[0].paragraphs[0].clone();
                let shape = para
                    .controls
                    .iter()
                    .position(|control| matches!(control, Control::Shape(_)))
                    .expect("사각형 컨트롤");
                para.controls = vec![para.controls.remove(shape)];
                (para, *height, None)
            }
            Block::SplitTable(count) | Block::SplitRows(count) => {
                let by_rows = matches!(block, Block::SplitRows(_));
                let mut spec = Spec::new(if by_rows { *count as u16 } else { 1 }, 1);
                spec.lines.insert((0, 0), if by_rows { 1 } else { *count });
                spec.flow_with_text = true;
                let first = next + 1;
                let mut para = table_paragraph(&spec, &mut next);
                let Some(Control::Table(inner)) = para.controls.first_mut() else {
                    unreachable!();
                };
                without_outer_margins(inner);
                inner.common.text_wrap = TextWrap::TopAndBottom;
                let inner_padding = i32::from(inner.padding.top) + i32::from(inner.padding.bottom);
                // 글줄은 안쪽 칸 하나를 나눠 쓰고, 행은 저마다 안 여백을 갖는다.
                let (step, tail, frame) = if by_rows {
                    (LINE_HEIGHT + inner_padding, 0, 0)
                } else {
                    (LINE_HEIGHT + LINE_SPACING, LINE_SPACING, inner_padding)
                };
                para.para_shape_id = spaced_shape;
                para.line_segs = vec![stored_line(y, LINE_HEIGHT)];
                let mut inner_y = 0;
                let mut inner_opening = 0;
                for cell in &mut inner.cells {
                    cell.height = if by_rows { step as u32 } else { 0 };
                }
                let lines = inner
                    .cells
                    .iter_mut()
                    .flat_map(|cell| &mut cell.paragraphs)
                    .enumerate();
                for (index, line) in lines {
                    if y + frame + inner_y + step - tail > room {
                        if inner_opening == 0 {
                            inner_opening = inner_y - tail + frame;
                        }
                        if pages.len() == 1 {
                            opening = y + inner_opening;
                        }
                        pages.push(Vec::new());
                        (y, inner_y, room) = (0, 0, budget);
                    }
                    line.line_segs =
                        vec![stored_line(if by_rows { 0 } else { inner_y }, LINE_HEIGHT)];
                    inner_y += step;
                    pages.last_mut().unwrap().push(first + index);
                }
                if inner_opening == 0 {
                    // 쪽을 넘지 않은 표 아래에는 문단 간격이 그대로 있다.
                    inner_opening = inner_y - tail + frame;
                    y += PARAGRAPH_SPACING;
                }
                inner.common.height = if by_rows {
                    count.saturating_mul(step as usize) as u32
                } else {
                    inner_opening as u32
                };
                y += inner_y - tail + frame;
                paragraphs.push(para);
                continue;
            }
        };
        let end = y - LINE_SPACING;
        if para_shape == boxed_shape && y > 0 {
            y += PARAGRAPH_SPACING;
        }
        if y + height > room {
            if pages.len() == 1 {
                opening = end;
            }
            pages.push(Vec::new());
            (y, room) = (0, budget);
        }
        para.para_shape_id = para_shape;
        para.line_segs = vec![stored_line(y, height)];
        pages.last_mut().unwrap().extend(mark);
        y += height + LINE_SPACING;
        if matches!(block, Block::Spaced) {
            y += PARAGRAPH_SPACING;
        }
        paragraphs.push(para);
    }
    let table = first_table(&mut document);
    table.cells[0].paragraphs = paragraphs;
    table.cells[0].height = padding as u32;
    table.common.height = (opening + padding) as u32;
    core.set_document(document);
    (saved_and_opened(&core, hwpx), pages)
}

/// `export_hwpx_native` 는 HWP 에서 온 문서에 표를 남겨 다시 열어도 HWP 규칙으로 조판한다. 여기서는
/// 한/글이 적은 HWPX 처럼 표 없이 저장한다.
fn saved_and_opened(core: &DocumentCore, hwpx: bool) -> DocumentCore {
    let bytes = if hwpx {
        serialize_hwpx(core.document()).expect("HWPX 저장")
    } else {
        core.export_hwp_native().expect("HWP 저장")
    };
    DocumentCore::from_bytes(&bytes).expect("다시 열기")
}

fn assert_stored_pages(name: &str, blocks: &[Block]) {
    let mut failed = Vec::new();
    for (kind, hwpx, offset) in [
        ("hwpx", true, 0),
        ("hwp", false, 0),
        ("내려앉은 hwpx", true, 675),
        ("내려앉은 hwp", false, 675),
    ] {
        let (core, stored) = stored_long_cell(blocks, offset, hwpx);
        let mut pages = shown(&core);
        for page in &mut pages {
            page.sort_unstable();
        }
        if pages != stored {
            let ends = |pages: &[Vec<usize>]| -> Vec<_> {
                pages
                    .iter()
                    .map(|page| (page.first().copied(), page.last().copied(), page.len()))
                    .collect()
            };
            failed.push(format!(
                "{kind}: 쪽마다 (첫, 끝, 수) {:?}, 저장 {:?}",
                ends(&pages),
                ends(&stored)
            ));
        }
    }
    assert!(failed.is_empty(), "{name}: {}", failed.join("\n"));
}

/// 글로 적은 내용. 수는 글줄 수, 글자는 `Block` 의 종류와 그 높이나 줄 수다.
fn blocks(text: &str) -> Vec<Block> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let count = || word[1..].parse::<i32>().expect("수");
        match &word[..1] {
            "S" => out.push(Block::Spaced),
            "E" => out.push(Block::Empty),
            "T" => out.push(Block::InlineTable(count())),
            "R" => out.push(Block::InlineShape(count())),
            "X" => out.push(Block::SplitTable(count() as usize)),
            "Y" => out.push(Block::SplitRows(count() as usize)),
            _ => out.extend((0..word.parse().expect("글줄 수")).map(|_| Block::Line)),
        }
    }
    out
}

/// 상자 앞의 빈 문단도 제 줄을 차지한다. 조각 상자가 그 줄을 세지 않으면 끝 줄들이 잘린다.
#[test]
fn blank_lines_before_boxes_count_in_every_part_of_a_long_cell() {
    for text in [
        "1 T4000 2 T2600 T7000 T6800 1 E T8600 1 T6600 1 E T5400 T7200",
        "T3800 S T4000 T6800 T7200 T5400 T1800 S T7000 T2200 T6800 T7600 E T5200 T1600 E E T2600 E E T2200",
    ] {
        assert_stored_pages(&format!("상자 앞 빈 줄 {text}"), &blocks(text));
    }
}

/// 쪽 끝의 그림 줄은 줄 상자가 들어가면 그 쪽에 남는다. 아래 줄간격은 쪽 밖으로 흐른다.
#[test]
fn an_inline_object_that_closes_a_page_leaves_its_line_spacing_behind() {
    assert_stored_pages(
        "쪽 끝 사각형",
        &blocks("R27000 R27000 R27500 7 R26000 R22000 R18500"),
    );
}

/// 한/글이 쪽 경계에서 나눈 한 칸짜리 안쪽 표는 한 쪽보다 짧아도 HWP 와 HWPX 에서 같은 줄에서 나뉜다.
#[test]
fn a_short_inner_table_stored_across_two_pages_is_split_there_in_both_formats() {
    assert_stored_pages("쪽에 걸친 안쪽 표", &blocks("20 X30 40"));
}

/// 쪽을 넘긴 안쪽 표 아래의 줄은 그 쪽 한가운데에 있다. 또 한 쪽을 열지 않는다.
#[test]
fn lines_below_an_inner_table_that_crossed_the_page_stay_on_its_page() {
    assert_stored_pages("쪽을 넘긴 안쪽 표 아래", &blocks("20 X30 2 S R2000 40"));
}

/// 쪽을 넘긴 안쪽 표 아래에는 문단 아래 간격이 끼지 않는다. 끼면 쪽 끝 줄이 다음 쪽으로 밀린다.
#[test]
fn an_inner_table_that_crossed_the_page_adds_no_paragraph_spacing_below_it() {
    let advance = LINE_HEIGHT + LINE_SPACING;
    // 안쪽 표가 남긴 줄 뒤를 사각형 하나로 채워 문단 간격보다 작은 자리만 남긴다.
    let filled = |height: i32| blocks(&format!("20 X35 R{height} 50"));
    let (core, stored) = stored_long_cell(&filled(LINE_HEIGHT), 0, true);
    let inner = core.document().sections[0]
        .paragraphs
        .iter()
        .flat_map(|para| &para.controls)
        .find_map(|control| match control {
            Control::Table(table) => Some(table),
            _ => None,
        })
        .expect("표")
        .cells[0]
        .paragraphs[21]
        .line_segs[0]
        .vertical_pos;
    assert!(stored.len() > 2 && inner > 0, "사각형 자리 {inner}");
    let height = cell_budget() - inner - advance - 100 - PARAGRAPH_SPACING / 4;
    assert_stored_pages("안쪽 표 아래 간격", &filled(height));
}

/// 같은 표는 HWP 와 HWPX 어느 쪽으로 저장해도 같은 행에서 쪽을 닫는다. 병합 칸이 걸친 행도 선언
/// 높이만 넘치고 내용이 들어가면 그 쪽에 남는다.
#[test]
fn a_table_breaks_at_the_same_rows_in_both_formats() {
    let mut failed = Vec::new();
    for (row_height, group_rows) in (1500..3000)
        .step_by(125)
        .flat_map(|height| [7u16, 35, 70].map(|rows| (height, rows)))
    {
        let mut spec = Spec::new(70, 2);
        spec.spans = (0..70 / group_rows)
            .map(|group| (group * group_rows, 0, group_rows, 1))
            .collect();
        let filled = table_paragraph(&spec, &mut 0);
        let mut core = blank();
        core.create_table_native(0, 0, 0, spec.rows, spec.cols)
            .expect("표");
        let mut document = core.document().clone();
        let table = first_table(&mut document);
        let Some(Control::Table(filled)) = filled.controls.into_iter().next() else {
            unreachable!();
        };
        *table = *filled;
        without_outer_margins(table);
        table.common.text_wrap = TextWrap::TopAndBottom;
        for cell in &mut table.cells {
            cell.height = row_height * u32::from(cell.row_span);
            for para in &mut cell.paragraphs {
                para.line_segs = vec![stored_line(0, LINE_HEIGHT)];
            }
        }
        table.common.height = 58_000 / row_height * row_height;
        core.set_document(document);
        let [hwpx, hwp] = [true, false].map(|hwpx| {
            shown(&saved_and_opened(&core, hwpx))
                .iter()
                .map(Vec::len)
                .collect::<Vec<_>>()
        });
        if hwpx != hwp {
            failed.push(format!(
                "행 {row_height}HU, 병합 {group_rows}행: HWPX {hwpx:?}, HWP {hwp:?}"
            ));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// 저장 줄이 없는 문단의 두 그림이 두 줄에 놓이고 그 사이에서 쪽이 나뉘면, 앞 쪽에 그린 그림을
/// 다음 쪽에 또 그리지 않는다. 또 그리면 그 높이만큼 뒤 글줄이 쪽 밖으로 밀린다.
#[test]
fn two_inline_pictures_on_two_lines_are_drawn_once_each() {
    let png = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/logo/logo-16.png"
    ))
    .expect("그림 파일");
    let mut failed = Vec::new();
    for before in [0, 15, 18, 20, 22, 24, 26, 28, 30, 34] {
        let mut core = blank();
        core.create_table_native(0, 0, 0, 1, 1).expect("표");
        let host = core.document().sections[0]
            .paragraphs
            .iter()
            .position(|para| para.controls.iter().any(|c| matches!(c, Control::Table(_))))
            .expect("표 문단");
        let control = core.document().sections[0].paragraphs[host]
            .controls
            .iter()
            .position(|c| matches!(c, Control::Table(_)))
            .expect("표");
        let template = {
            let mut document = core.document().clone();
            let mut para = first_table(&mut document).cells[0].paragraphs[0].clone();
            para.line_segs.clear();
            para
        };
        for _ in 0..2 {
            core.insert_picture_in_cell_native(
                0,
                host,
                0,
                &[(control, 0, 0)],
                &png,
                30000,
                15000,
                16,
                16,
                "png",
                "그림",
                None,
                None,
            )
            .expect("그림");
        }
        let mut document = core.document().clone();
        let table = first_table(&mut document);
        table.page_break = TablePageBreak::RowBreak;
        table.common.treat_as_char = false;
        table.raw_ctrl_data.clear();
        let mut pictures = table.cells[0].paragraphs[0].clone();
        pictures.line_segs.clear();
        assert_eq!(pictures.controls.len(), 2);
        for picture in &mut pictures.controls {
            let Control::Picture(picture) = picture else {
                unreachable!();
            };
            picture.common.treat_as_char = true;
        }
        let mut next = 0;
        let mut line = || {
            next += 1;
            let mut para = template.clone();
            para.insert_text_at(0, &format!("L{next:04}"));
            para.line_segs.clear();
            para
        };
        let mut paragraphs: Vec<_> = (0..before).map(|_| line()).collect();
        paragraphs.push(pictures);
        paragraphs.extend((0..30).map(|_| line()));
        table.cells[0].paragraphs = paragraphs;
        core.set_document(document);
        let core = saved_and_opened(&core, true);

        fn count(node: &RenderNode) -> usize {
            usize::from(matches!(node.node_type, RenderNodeType::Image(_)))
                + node.children.iter().map(count).sum::<usize>()
        }
        let drawn: Vec<_> = (0..core.page_count())
            .map(|page| count(&core.build_page_render_tree(page).expect("렌더 트리").root))
            .collect();
        let mut marks: Vec<_> = shown(&core).into_iter().flatten().collect();
        marks.sort_unstable();
        if drawn.iter().sum::<usize>() != 2 || marks != (1..=before + 30).collect::<Vec<_>>() {
            failed.push(format!(
                "앞 {before}줄: 쪽마다 그림 {drawn:?}, 보이는 글줄 {} / {}",
                marks.len(),
                before + 30
            ));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// 한 쪽을 다 채운 글자처럼 취급한 표의 칸에 글을 치면 표가 길어진다. 표 높이를 저장 줄에 맞추고
/// 쪽을 다시 나누는 일은 한 번에 끝나야 한다. 늘어난 만큼 다른 행을 누르면 내용이 꽉 찬 병합 칸이
/// 도로 커져 높이가 매번 달라지고, 거듭 부르다가 브라우저의 1MB 스택이 넘쳐 엔진이 멈춘다.
#[test]
fn typing_into_an_inline_table_as_long_as_the_page_never_stops_the_engine() {
    let rows = 42;
    let row_height = cell_budget() / rows;
    let mut spec = Spec::new(rows as u16, 2);
    spec.spans.push((0, 0, 2, 1));
    spec.lines.insert((0, 0), 2);
    let filled = table_paragraph(&spec, &mut 0);
    let mut core = blank();
    core.create_table_native(0, 0, 0, spec.rows, spec.cols)
        .expect("표");
    let mut document = core.document().clone();
    let host = document.sections[0]
        .paragraphs
        .iter()
        .position(|para| para.controls.iter().any(|c| matches!(c, Control::Table(_))))
        .expect("표 문단");
    let table = first_table(&mut document);
    let Some(Control::Table(filled)) = filled.controls.into_iter().next() else {
        unreachable!();
    };
    *table = *filled;
    table.common.treat_as_char = true;
    without_outer_margins(table);
    for cell in &mut table.cells {
        cell.height = row_height as u32 * u32::from(cell.row_span);
        for (line, para) in cell.paragraphs.iter_mut().enumerate() {
            let y = line as i32 * (LINE_HEIGHT + LINE_SPACING);
            para.line_segs = vec![stored_line(y, LINE_HEIGHT)];
        }
    }
    table.common.height = (rows * row_height) as u32;
    document.sections[0].paragraphs[host].line_segs = vec![stored_line(0, rows * row_height)];
    core.set_document(document);
    // 셋째는 HWP 에서 온 문서를 HWPX 로 내보낸 것이다. 한/글이 적은 HWPX 와 조판 규칙이 다르다.
    let exported = core.export_hwpx_native().expect("HWPX 내보내기");
    for core in [
        saved_and_opened(&core, true),
        saved_and_opened(&core, false),
        DocumentCore::from_bytes(&exported).expect("다시 열기"),
    ] {
        std::thread::Builder::new()
            .stack_size(1 << 20)
            .spawn(move || {
                let mut core = core;
                let control = core.document().sections[0].paragraphs[host]
                    .controls
                    .iter()
                    .position(|c| matches!(c, Control::Table(_)))
                    .expect("표");
                for line in 0..45 {
                    let path = [(control, 9, line)];
                    core.insert_text_in_cell_by_path(0, host, &path, 0, "L0001")
                        .expect("입력");
                    core.split_paragraph_in_cell_by_path(0, host, &path, 5, None)
                        .expect("줄 바꿈");
                }
                assert!(core.page_count() >= 1);
            })
            .expect("스레드")
            .join()
            .expect("입력이 끝난다");
    }
}
