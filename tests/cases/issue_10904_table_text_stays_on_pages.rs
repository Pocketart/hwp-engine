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

/// 표지가 모두 한 번씩만 보이는지 검사하고 쪽마다의 수를 돌려준다.
fn assert_all_shown(name: &str, spec: &Spec, before: usize) -> Vec<usize> {
    let (core, marks) = document(spec, before);
    let pages = shown(&core);
    let mut count = vec![0usize; marks + 1];
    for mark in pages.iter().flatten() {
        count[*mark] += 1;
    }
    let outside = may_stay_outside(&core, before);
    let missing: Vec<_> = (1..=marks)
        .filter(|mark| count[*mark] == 0 && !outside.contains(mark))
        .collect();
    let twice: Vec<_> = (1..=marks).filter(|&mark| count[mark] > 1).collect();
    let per_page: Vec<_> = pages.iter().map(Vec::len).collect();
    assert!(
        missing.is_empty() && twice.is_empty(),
        "{name}: 글줄 {marks}개 가운데 보이지 않음 {missing:?}, 두 번 {twice:?} (쪽마다 {per_page:?})"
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

const LINE_HEIGHT: i32 = 1000;
const LINE_SPACING: i32 = 600;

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
