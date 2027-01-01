//! Issue #4396 — HWPX 필드 `<hp:parameters>` 가 HWP5 왕복(HWPX→HWP→HWPX) 후
//! `Command` 하나로 축소되던 손실.
//!
//! ## 범위 (2026-08 리뷰로 확정)
//!
//! - **HWPX↔HWPX**: `Field::parameters`(`ParameterList` — OWPML `hp:ParameterList` 5종
//!   그대로) 로 완전 보존한다. OWPML 이 `<hp:parameters>` 구조를 규정하므로 옳은 수정.
//! - **HWPX→HWP5→HWPX**: HWP5 has a place for `Command`, for `Prop` (the byte of the field in `CTRL_HEADER`) and for
//!   the number of a comment. These come back. HWP5 has no place for the other parameters (`Direction`, `HelpState`,
//!   `Path`, `Category`, `TargetType`, `DocOpenType`): see `pdf/hwpspec-2024.pdf` §4.2.8, §4.2.10.11 and §4.2.10.15.
//!   An `item_id` of our own in `CTRL_DATA` could be the same as one of `0x4000+idx` in
//!   `document_core::converters::hwpx_to_hwp`. `serializer::control::field_parameter_loss_warning` writes a warning
//!   for the parameters without a place. Its tests are in `src/serializer/control/tests.rs`.
//!
//! 이 파일은 **HWPX↔HWPX 보존**(GREEN, 새로 확보된 계약)과 **HWP5 경유 손실이 여전히
//! 현재 상태임을 문서화**(회귀 시 이 테스트가 깨지도록) 하는 두 가지를 검사한다.
//!
//! fixture: `samples/누름틀-2024.hwpx` — 이슈에 실린 정확한 재현 샘플
//! (section 0 paragraph 0 필드가 Prop(integerParam)/Command(stringParam)/
//! Direction(stringParam) 3개 파라미터를 가진 `<hp:parameters cnt="3">`).

use std::fs;
use std::path::Path;

use rhwp::model::control::{Control, Field, Parameter};
use rhwp::model::document::Document;
use rhwp::parser::hwpx::parse_hwpx;
use rhwp::serializer::hwpx::serialize_hwpx;
use rhwp::wasm_api::HwpDocument;

const SAMPLE: &str = "samples/누름틀-2024.hwpx";

fn sample_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(SAMPLE)
}

/// 문서 순회 순서로 필드 컨트롤을 전부 모은다(섹션→문단→컨트롤 순, 안정적인 순서).
fn collect_fields(doc: &Document) -> Vec<&Field> {
    doc.sections
        .iter()
        .flat_map(|s| &s.paragraphs)
        .flat_map(|p| &p.controls)
        .filter_map(|c| match c {
            Control::Field(f) => Some(f),
            _ => None,
        })
        .collect()
}

fn param_name(p: &Parameter) -> Option<&str> {
    match p {
        Parameter::Boolean { name, .. }
        | Parameter::Integer { name, .. }
        | Parameter::Float { name, .. }
        | Parameter::String { name, .. } => name.as_deref(),
        Parameter::List(list) => list.name.as_deref(),
    }
}

/// [#4396] HWPX→HWPX 재직렬화 후에도 `Field::parameters` 트리가 완전히 보존된다 —
/// OWPML `hp:ParameterList` 가 규정하는 구조 그대로(이름·타입·값, Prop/Direction 등
/// 전부). 이 계약은 `raw_parameters_xml` 바이트 정확 캐시와 별개로 구조화된 트리에도
/// 성립해야 한다.
#[test]
fn field_parameters_tree_fully_preserved_across_pure_hwpx_roundtrip() {
    let bytes = fs::read(sample_path()).expect("샘플 읽기");
    let doc1 = parse_hwpx(&bytes).expect("원본 파싱");
    let fields1 = collect_fields(&doc1);
    assert!(!fields1.is_empty(), "샘플에 필드가 있어야 함");

    let multi_param_idx = fields1
        .iter()
        .position(|f| f.parameters.items.len() > 1)
        .unwrap_or_else(|| panic!("전제 실패: {SAMPLE} 에 다중 파라미터 필드가 없음"));
    let original_names: Vec<&str> = fields1[multi_param_idx]
        .parameters
        .items
        .iter()
        .filter_map(param_name)
        .collect();
    assert!(
        original_names.contains(&"Prop") && original_names.contains(&"Direction"),
        "전제 실패: 필드[{multi_param_idx}] 에 Prop/Direction 이 없음: {original_names:?}"
    );

    let out = serialize_hwpx(&doc1).expect("HWPX 재직렬화");
    let doc2 = parse_hwpx(&out).expect("HWPX 재파싱");
    let fields2 = collect_fields(&doc2);
    assert_eq!(
        fields1.len(),
        fields2.len(),
        "HWPX 왕복 후 필드 개수가 달라짐"
    );

    let f1 = &fields1[multi_param_idx];
    let f2 = &fields2[multi_param_idx];
    assert_eq!(
        f1.parameters.items.len(),
        f2.parameters.items.len(),
        "HWPX↔HWPX 왕복인데 파라미터 개수가 달라짐 — 필드[{multi_param_idx}]: \
         원본={:?} 왕복후={:?}",
        f1.parameters.items,
        f2.parameters.items
    );
    let names2: Vec<&str> = f2.parameters.items.iter().filter_map(param_name).collect();
    for name in &original_names {
        assert!(
            names2.contains(name),
            "HWPX↔HWPX 왕복 후 파라미터 '{name}' 이 사라짐 — 왕복후={names2:?}"
        );
    }
}

/// HWPX to HWP5 and back: `Command` and `Prop` have a place in HWP5 and come back. `Direction` has none and is lost.
/// The test also keeps the number of fields.
#[test]
fn field_parameters_without_a_place_in_hwp5_are_lost_after_a_roundtrip_known_limitation() {
    let bytes = fs::read(sample_path()).expect("샘플 읽기");
    let doc1 = parse_hwpx(&bytes).expect("원본 파싱");
    let fields1 = collect_fields(&doc1);
    let multi_param_idx = fields1
        .iter()
        .position(|f| f.parameters.items.len() > 1)
        .unwrap_or_else(|| panic!("전제 실패: {SAMPLE} 에 다중 파라미터 필드가 없음"));
    let original_command = fields1[multi_param_idx].command.clone();
    assert!(
        !original_command.is_empty(),
        "전제 실패: command 가 비어있음"
    );

    let mut hwpx_doc = HwpDocument::from_bytes(&bytes).expect("HWPX 파싱(convert 준비)");
    let hwp_bytes = hwpx_doc
        .export_hwp_with_adapter()
        .expect("HWPX→HWP5 변환(rhwp convert)");
    let hwp_doc = HwpDocument::from_bytes(&hwp_bytes).expect("HWP5 재파싱");
    let final_bytes = hwp_doc
        .export_hwpx_native()
        .expect("HWP5→HWPX 변환(rhwp export-hwpx)");
    let doc3 = parse_hwpx(&final_bytes).expect("최종 HWPX 재파싱");
    let fields3 = collect_fields(&doc3);

    assert_eq!(
        fields1.len(),
        fields3.len(),
        "HWP5 왕복 후 필드 '개수' 는 어긋나면 안 됨(파라미터 손실과 별개 계약)"
    );

    let f3 = &fields3[multi_param_idx];
    // 실제 슬롯이 있는 command 는 반드시 살아남아야 한다 — 이게 깨지면 손실 범위가
    // 확대된 것(악화), #4396 이 고치려던 것보다 더 나쁜 회귀다.
    assert_eq!(
        f3.command, original_command,
        "command 자체가 손실됨 — HWP5 CTRL_HEADER 슬롯까지 깨진 심각한 회귀"
    );

    // If `Direction` comes back, somebody found a place for it in HWP5. Then change this test and the text above.
    let names3: Vec<&str> = f3.parameters.items.iter().filter_map(param_name).collect();
    assert!(
        names3.contains(&"Prop") && !names3.contains(&"Direction"),
        "`Prop` must come back from HWP5, and `Direction` has no place there: {names3:?}"
    );
}
