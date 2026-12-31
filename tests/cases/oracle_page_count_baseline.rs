//! 관계형·고정형: 기존 계약을 유지하고 #7754~#7765의 수용한 원본 범위를 복원한다.
//! 주석 갱신: 2026-11-22T12:10:07+09:00; 직전 파일 변경: 2026-11-22T06:28:45+09:00 35438e228d53f2c1e81dd4082dd5721c96c1db3d.
//! 복원 원본 측정: 2026-11-22 KST,96DPI·Print·PDFium·보정 전2px raw, 각 독립 Print와 같은 전체 쪽수.
//! Native/fresh WASM 전쪽 최저: 7754 평문24쪽98.29/98.22%,7755 315쪽98.40/98.40%,
//! 7756 1쪽99.00/98.99%,7757 3쪽99.78/99.80%,7759 1쪽99.94/99.94%,7760 19쪽99.18/99.18%,
//! 7761 HWP46쪽99.98/99.98%,7762 HWPX46쪽99.98/99.98%,7765 HWP64쪽98.08/98.11%·HWPX64쪽98.69/98.69%.
//! 근거: mydocs/pr/assets/issues7754_7765/source32/README.md; 시장구조조사의 선행 전쪽 교차 증거는 같은 상위 market-source7/README.md.
//! 1-up 등록의 재검증: 2026-11-22 KST, 같은 96DPI·보정 전2px raw·전쪽, 시장315쪽98.40/98.40%, 수출입19쪽99.18/99.18%.
//! 해당 Native/fresh WASM TSV: mydocs/pr/assets/issues7754_7765/source36/issues/{native,wasm}/candidate/.
//! 이번 복원 범위 밖 입력의 기존 계약·근거는 아래 기록을 유지한다. 시스템 글꼴을 요구하지 않는다.
//! 한글 정답지 PDF 대비 쪽수 원장 — 저장소 자산만으로 재현하는 v1.0 조판 판정.
//!
//! # 왜 필요한가
//!
//! v1.0 의 목표는 "한컴오피스와 같은 조판" 이고, 그 1차 지표는 **같은 문서를 몇 쪽으로
//! 조판하는가** 다. #5585 가 그 축을 10,000 문서로 재어 462 건(4.6%) 불일치를 보고했는데,
//! 그 측정은 **비공개 코퍼스와 한글 2022 설치본**이 있어야 재현된다. 외부 기여자는 자기
//! 변경이 그 축을 건드렸는지 확인할 방법이 없다.
//!
//! 이 저장소는 `pdf/` 에 한글이 직접 뽑은 출력 573 장을 갖고 있다. 그 쪽수는 **한글이 이
//! 문서를 몇 쪽으로 조판했는가** 의 정답이다. 이 시험은 그 정답지와 rhwp `page_count()` 를
//! 전수 대조해 **같은 축을 저장소 자산만으로** 판정한다 — 클론만 있으면 누구나 돌린다.
//!
//! # 판정 규약 (`overflow_cell_baseline` 과 같은 래칫)
//!
//! 픽스처 한 줄은 `상대경로 <TAB> 정답지쪽수(쉼표구분) <TAB> 기준선의 rhwp쪽수` 다.
//!
//! - rhwp 값이 **정답지와 일치** 하면 통과. 기준선이 무엇이든 상관없다(개선은 언제나 통과).
//! - 일치하지 않으면, 정답지와의 **차이가 기준선보다 커지지 않아야** 통과.
//! - 픽스처에 없는 문서가 정답지와 어긋나면 신규 발생으로 실패.
//!
//! 즉 현재 맞는 문서는 **하드 게이트**(어긋나는 순간 실패)이고, 지금 어긋난 문서는
//! 더 나빠질 때만 실패한다. 이 규약은 `local_validation.md` §4.3.0.1 의 "가능하면 최소
//! 공개 fixture 와 자동 래칫을 마련한다" 를 이 축에 적용한 것이다.
//!
//! # 모아 찍기 선언과 독립 PDF의 논리 쪽 대응
//!
//! `print_method` 가 모아 찍기(4·5)면 한글이 한 장에 여러 쪽을 실어 뽑으므로 장 수가 애초에
//! 다르다(`model::document::print_method_implies_nup` 주석의 실측표). 픽스처 생성 단계에서
//! 제외하며, 이 시험도 같은 값을 확인해 이중으로 막는다. 단, 별도로 만든 독립 1-up
//! Print PDF의 논리 쪽 대응을 전쪽 Native/fresh WASM 98% 이상으로 검증한 등록은
//! 원본/PDF/양쪽 TSV의 SHA와 모든 쪽을 확인한 뒤 정확한 쪽수 대조를 유지한다.
//!
//! **정답지의 용지 방향 같은 간접 신호로 추측하지 않는다.** 세로로 뽑힌 정답지를 2-up 으로
//! 오인하면 진짜 불일치를 삼킨다 — 픽스처를 만들며 실제로 겪었다(`hancom-hwp/hwpx-02.hwp`
//! 가 그렇게 가려졌다). 문서가 스스로 선언한 값만 쓴다.
//!
//! # 픽스처 재생성
//!
//! ```bash
//! python tools/oracle_page_count/regenerate.py --rhwp target/release-test/rhwp.exe
//! ```
#![cfg(not(target_arch = "wasm32"))]

include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/support/deferred_exam_scope.rs"
));
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/support/exam_fixtures.rs"
));

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rhwp::document_core::DocumentCore;
use rhwp::model::document::print_method_implies_nup;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};

#[macro_use]
mod parts {
    include!("../common/parts.rs");
}

mod logical_page_reference {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/support/oracle_logical_page_reference.rs"
    ));
}

const BASELINE_PATH: &str = "tests/fixtures/oracle_page_count_baseline.tsv";
const DEDICATED_PAGE_COUNT_FIXTURES: &[(&str, &str)] = &[(
    "samples/issue2063_huge_cellbreak_table.hwp",
    "tests/issue_2063.rs::huge_cellbreak_table_paginates_without_quadratic_blowup",
)];

#[derive(Clone)]
struct Row {
    /// 한글이 뽑은 쪽수. 원본 형식·한컴 엔진이 확인된 canonical PDF만 모은다.
    /// 미표기·kopub/no-ttf 쪽수는 섞지 않는다 (#6374).
    oracle: Vec<u32>,
    /// 이 기준선을 찍을 때의 rhwp 쪽수.
    baseline: u32,
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn dedicated_page_count_fixture(rel: &str) -> Option<&'static str> {
    DEDICATED_PAGE_COUNT_FIXTURES
        .iter()
        .find_map(|(path, owner)| (*path == rel).then_some(*owner))
}

fn load_baseline() -> BTreeMap<String, Row> {
    let path = repo_root().join(BASELINE_PATH);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("기준선 읽기 실패 {}: {e}", path.display()));
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split('\t');
        let rel = parts.next().expect("기준선 열 1(경로)");
        if is_deferred_fixture(Path::new(rel)) || is_deferred_exam_document(rel) {
            continue;
        }
        let oracle_raw = parts.next().expect("기준선 열 2(정답지 쪽수)");
        let baseline_raw = parts.next().expect("기준선 열 3(기준 rhwp 쪽수)");
        let oracle: Vec<u32> = oracle_raw
            .split(',')
            .map(|s| s.trim().parse().expect("정답지 쪽수"))
            .collect();
        let baseline: u32 = baseline_raw.trim().parse().expect("기준 rhwp 쪽수");
        out.insert(rel.to_string(), Row { oracle, baseline });
    }
    assert!(!out.is_empty(), "기준선이 비어 있다: {BASELINE_PATH}");
    out
}

/// 문서 하나의 쪽수와 모아찍기 여부. 로드 실패는 이 게이트의 관심사가 아니다
/// (파싱 회귀는 기존 스위트가 잡는다).
fn measure(path: &Path) -> Option<(u32, bool)> {
    let bytes = std::fs::read(path).ok()?;
    let doc = DocumentCore::from_bytes(&bytes).ok()?;
    let nup = print_method_implies_nup(doc.document().doc_info.print_method);
    if path.ends_with("samples/basic/KTX-003.hwp") {
        verify_ktx_single_page_content(&doc);
    }
    if path.ends_with("samples/hwpx/hancom-hwp/issue_157.hwp") {
        verify_shareholder_forms_content(&doc);
    }
    Some((doc.page_count(), nup))
}

/// 독립 Print의 소집공고·참석장과 마지막 날짜·주의 문구가 실제 두 쪽에
/// 각각 한 번 남아 있어야 한다. 내용 손실로 쪽수만 맞추는 통과를 막는다.
fn verify_shareholder_forms_content(doc: &DocumentCore) {
    assert_eq!(doc.page_count(), 2, "독립 Print의 두 주주총회 서식");
    let mut owners = BTreeMap::<String, Vec<u32>>::new();
    fn collect(node: &RenderNode, page: u32, owners: &mut BTreeMap<String, Vec<u32>>) {
        if matches!(node.node_type, RenderNodeType::TextLine(_)) {
            let text = node
                .children
                .iter()
                .filter_map(|child| match &child.node_type {
                    RenderNodeType::TextRun(run) => Some(run.display_or_text()),
                    _ => None,
                })
                .collect::<String>();
            owners.entry(text).or_default().push(page);
        }
        for child in &node.children {
            collect(child, page, owners);
        }
    }
    for page in 0..doc.page_count() {
        let tree = doc
            .build_page_render_tree(page)
            .expect("주주총회 서식 실제 쪽");
        collect(&tree.root, page, &mut owners);
    }
    for (text, page) in [
        ("주주총회 소집공고", 0),
        ("주주총회 참석장", 1),
        ("2026년       월       일", 1),
        ("※ 주주총회 참석자는 신분증을 필히 지참하시기 바랍니다.", 1),
    ] {
        assert_eq!(
            owners.get(text).map(Vec::as_slice),
            Some([page].as_slice()),
            "서식 내용의 쪽 소속·누락·중복: {text}"
        );
    }
}

/// 독립 PDF의 지도·시간표·운임표·주의 문구 관계를 기존 동일 원본 검사에서 보호한다.
fn verify_ktx_single_page_content(doc: &DocumentCore) {
    assert_eq!(
        doc.page_count(),
        1,
        "독립 PDF의 전체 내용은 같은 한 쪽에 속한다"
    );
    let tree = doc.build_page_render_tree(0).expect("KTX 원본 첫 쪽");
    fn collect<'a>(node: &'a RenderNode, lines: &mut Vec<(String, &'a RenderNode)>) {
        if matches!(node.node_type, RenderNodeType::TextLine(_)) {
            let text = node
                .children
                .iter()
                .filter_map(|child| match &child.node_type {
                    RenderNodeType::TextRun(run) => Some(run.display_or_text()),
                    _ => None,
                })
                .collect::<String>();
            lines.push((text, node));
        }
        for child in &node.children {
            collect(child, lines);
        }
    }
    let mut lines = Vec::new();
    collect(&tree.root, &mut lines);
    let line = |text: &str| {
        let hits: Vec<_> = lines.iter().filter(|(value, _)| value == text).collect();
        assert_eq!(hits.len(), 1, "KTX 내용의 누락·중복: {text}");
        hits[0].1
    };
    let map = line("KTX 노선도");
    let time = line("KTX 소요시간");
    let fare = line("KTX 운임안내");
    let minimum = line("최저운임");
    let honam = line("호남선 (단위:원)");
    let gyeongbu = line("경부선 (단위:원)");
    let notice = line("※ KTX 소요 시간과 운임은 철도청의 사정에 따라 변동할 수 있습니다.");
    assert!(
        map.bbox.x < time.bbox.x,
        "지도 제목은 시간표의 왼쪽 단에 속한다"
    );
    for pair in [time, fare, minimum, honam, gyeongbu, notice].windows(2) {
        assert!(
            pair[0].bbox.y + pair[0].bbox.height <= pair[1].bbox.y,
            "시간표·운임 제목·최저운임·두 노선표·마지막 주의 문구의 순서와 비겹침을 유지한다"
        );
    }
}

/// 정답지와의 거리. 여러 정답지가 있으면 가장 가까운 것을 쓴다.
fn gap(oracle: &[u32], got: u32) -> u32 {
    oracle
        .iter()
        .map(|&o| o.abs_diff(got))
        .min()
        .expect("정답지 쪽수는 최소 1개")
}

/// No page count is farther from the count of Hancom's PDF than its limit.
fn the_page_counts_stay_near_hancom(part: usize) {
    let root = repo_root();
    let logical_pages = logical_page_reference::load(&root)
        .unwrap_or_else(|error| panic!("read the references of logical pages: {error}"));
    let rows: Vec<(PathBuf, String, Row)> = load_baseline()
        .into_iter()
        .filter(|(rel, _)| dedicated_page_count_fixture(rel).is_none())
        .map(|(rel, row)| (root.join(&rel), rel, row))
        .collect();
    let mut failures = Vec::new();
    for (path, rel, row) in parts::files_of_part(part, rows, |(path, _, _)| path) {
        let Some((got, nup)) = measure(&path) else {
            continue;
        };
        if nup
            && logical_pages
                .get(&rel)
                .is_none_or(|pages| row.oracle != [*pages])
        {
            // A PDF with several pages on one sheet does not have the page count of the document.
            failures.push(format!(
                "{rel}: prints several pages on one sheet, and has no reference for its logical pages"
            ));
            continue;
        }
        let (now, before) = (gap(&row.oracle, got), gap(&row.oracle, row.baseline));
        if now > before {
            failures.push(format!(
                "{rel}: Hancom has {:?} pages. The engine had {} and now has {got}",
                row.oracle, row.baseline
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "Page counts are farther from Hancom's. For an intended change, make the limits again:\n\
         python tools/oracle_page_count/regenerate.py --rhwp target/release-test/rhwp\n{}",
        failures.join("\n")
    );
}

tests_of_parts!(the_page_counts_stay_near_hancom);
