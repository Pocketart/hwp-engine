//! Task #1552 — `samples/*.hwp` 전수 HWP5 roundtrip 무손실 baseline 게이트.
//!
//! `mydocs/manual/hwp5_roundtrip_baseline.md` 의 등급 체계를 코드로 고정한다.
//! `hwpx_roundtrip_baseline.rs`(Task #1315)의 HWP5 대응.
//!
//! 검사(C1~C5): IR 뼈대 diff 0 + BinData 스트림 보존(decompressed 내용) +
//! CFB 구조 + 페이지수 복원(rhwp 자기 일관) + 2-round 안정성.
//!
//! - **A (baseline)**: 위 전부 통과. 목록에 없는 신규 HWP5 샘플도 자동 포함.
//! - **B (xfail)**: 식별된 결함으로 제외(사유 필수). 통과하게 되면 `xfail_entries_still_fail`
//!   가 실패 → baseline 승격.
//! - **자동 제외**: HWP5(`FileFormat::Hwp`)가 아닌 `.hwp`(HWP3 등), 배포용 문서
//!   (`header.distribution`), 비밀번호 암호 문서 — 일반 gate는 비밀번호를 받지 않아
//!   serializer 결함을 판정할 수 없으므로 범위 밖. 암호 fixture는 전용 test가 담당한다.
//!
//! 주의: 구조(뼈대)+BinData+페이지(자기일관) 보존 검증이며 시각 충실도 보장이 아니다.
//! 외부 한글-only 페이지 붕괴(convert 경로 등)는 `output/poc/fidelity/` 한글 harness 보조.

include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/support/deferred_exam_scope.rs"
));
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/support/exam_fixtures.rs"
));

#[macro_use]
mod parts {
    include!("common/parts.rs");
}

mod preserved_format_inputs {
    include!("common/preserved_format_inputs.rs");
}

use std::path::{Path, PathBuf};

use rhwp::diagnostics::hwp5_roundtrip_batch::baseline_check;
use rhwp::parser::{detect_format, parse_document, FileFormat, ParseError};

const SAMPLES_ROOT: &str = "samples";

/// 전용 장기 sentinel 이 담당하는 fixture.
///
/// `issue2063_huge_cellbreak_table.hwp` 는 5만+ 셀 CellBreak 표로, roundtrip
/// 무손실보다 페이지네이션 성능/페이지 pin 이 핵심이다. `tests/issue_2063.rs` 가
/// 그 축을 직접 검증하므로 전수 roundtrip baseline 에서 중복 조판하지 않는다.
const DEDICATED_SLOW_FIXTURES: &[(&str, &str)] = &[(
    "issue2063_huge_cellbreak_table.hwp",
    "issue_2063 sentinel 이 초대형 CellBreak 표 페이지네이션을 전담",
)];

/// B등급 (xfail) — (상대 경로, 사유). 사유 없는 등록 금지.
///
/// 과거 `serialize_document`(HWP5 직렬화)의 **BinData 그림 스트림 드롭**(F1, Task #1552
/// 조사) 9건이 등록되어 있었으나, Task #1554 에서 대응 BinData 레코드 없는 고아 /BinData
/// 스트림을 `extra_streams` 로 보존하도록 수정하여 전건 baseline 승격(목록에서 제거).
const XFAIL: &[(&str, &str)] = &[];

fn rel_of(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .expect("strip_prefix")
        .to_string_lossy()
        .replace('\\', "/")
}

/// `samples/` 에서 `.hwp` 를 재귀 수집해 루트 기준 상대 경로(슬래시 구분)로 반환.
fn collect_samples() -> Vec<(PathBuf, String)> {
    fn walk(dir: &Path, root: &Path, acc: &mut Vec<(PathBuf, String)>) {
        let entries = std::fs::read_dir(dir).expect("samples 읽기 실패");
        for entry in entries {
            let path = entry.expect("디렉토리 항목 읽기 실패").path();
            if is_deferred_exam_document(path.to_string_lossy().as_ref()) {
                continue;
            }
            if path.is_dir() {
                walk(&path, root, acc);
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("hwp"))
            {
                let rel = rel_of(&path, root);
                acc.push((path, rel));
            }
        }
    }
    let root = Path::new(SAMPLES_ROOT);
    let mut acc = Vec::new();
    walk(root, root, &mut acc);
    preserved_format_inputs::append_preserved_hwp5_inputs(&mut acc);
    acc.retain(|(path, _)| !is_deferred_fixture(path));
    acc.sort_by(|a, b| a.1.cmp(&b.1));
    assert!(!acc.is_empty(), "samples 에 .hwp 샘플이 없음");
    acc
}

fn in_list(list: &[(&str, &str)], rel: &str) -> bool {
    list.iter().any(|(name, _)| *name == rel)
}

/// 범위 밖(자동 제외) 여부: HWP5 가 아니거나(HWP3 등), 배포용 또는 비밀번호 암호 문서.
///
/// 이 gate는 비밀번호 입력을 제공하지 않으므로 암호 문서는 여기서 직렬화 결함을
/// 판정할 수 없다. 암호문 fixture는 전용 password test에서 해독·저장 회귀를 다룬다.
/// `Some(사유)` 면 제외 대상.
fn out_of_scope(bytes: &[u8]) -> Option<&'static str> {
    if detect_format(bytes) != FileFormat::Hwp {
        return Some("HWP5 아님(HWP3/HWPML 등)");
    }
    match parse_document(bytes) {
        Ok(doc) if doc.header.distribution => Some("배포용 문서"),
        Err(ParseError::EncryptedDocument) => Some("비밀번호 암호 문서(전용 fixture gate)"),
        _ => None,
    }
}

/// A save keeps each sample of the part. The lists above have the samples that the test leaves out.
fn a_save_keeps_the_document(part: usize) {
    let samples = collect_samples()
        .into_iter()
        .filter(|(_, rel)| !in_list(XFAIL, rel) && !in_list(DEDICATED_SLOW_FIXTURES, rel))
        .collect();
    let mut failures = Vec::new();
    let mut examined = 0;
    for (path, rel) in parts::files_of_part(part, samples, |(path, _)| path) {
        let bytes = std::fs::read(&path).expect("read the sample");
        if out_of_scope(&bytes).is_some() {
            continue;
        }
        examined += 1;
        if let Err(reason) = baseline_check(&bytes) {
            failures.push(format!("  {rel}: {reason}"));
        }
    }
    assert!(examined > 0, "part {part} examines no sample");
    assert!(
        failures.is_empty(),
        "A save loses something in {} of {examined} samples. Repair it, or add the sample to XFAIL with the reason:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

tests_of_parts!(a_save_keeps_the_document);

/// B등급(xfail) 샘플은 여전히 실패해야 한다 — 통과하게 되면 baseline 승격 필요.
#[test]
fn xfail_entries_still_fail() {
    for (name, reason) in XFAIL {
        let path = Path::new(SAMPLES_ROOT).join(name);
        assert!(path.exists(), "XFAIL 샘플 실종: {name} (목록 정비 필요)");
        let bytes = std::fs::read(&path).expect("읽기 실패");
        assert!(
            out_of_scope(&bytes).is_none(),
            "XFAIL 은 범위 내(HWP5·비암호·비배포·편집가능) 샘플이어야 함: {name}"
        );
        assert!(
            baseline_check(&bytes).is_err(),
            "XFAIL 샘플이 통과함: {name} — baseline 으로 승격하고 XFAIL 에서 제거하라 (사유였던 결함: {reason})"
        );
    }
}
