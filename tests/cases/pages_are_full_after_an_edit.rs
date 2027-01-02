//! After new lines or a deletion, a page ends where it is full, and not where a page of the saved file ended.
//!
//! A saved file tells where each of its pages starts. An edit before such a place makes the page longer or shorter. If the
//! layout still starts a page there, the page before it ends with a large empty space.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::model::control::Control;
use rhwp::model::paragraph::ColumnBreakType;
use rhwp::model::table::TablePageBreak;
use rhwp::renderer::render_tree::{RenderNode, RenderNodeType};
use rhwp::DocumentCore;

use lost_letters::{hidden, more};

#[path = "../../measure/lost_letters.rs"]
#[allow(dead_code)]
mod lost_letters;

#[derive(Default)]
struct Page {
    /// The lower side of the body, or the upper side of the notes.
    bottom: f64,
    /// The lower side of the last thing in the body.
    content: f64,
    /// Top, height, section, paragraph and line of the first text in the body. None: the page starts with a table.
    first: Option<(f64, f64, Option<[usize; 3]>)>,
    /// Section, paragraph and object number of each table, with its lower side and the lower side of its first row.
    tables: Vec<([usize; 3], f64, f64)>,
    /// Section, paragraph and height of each picture.
    pictures: Vec<([usize; 2], f64)>,
}

fn read(node: &RenderNode, in_body: bool, page: &mut Page) {
    let in_body = in_body || matches!(node.node_type, RenderNodeType::Body { .. });
    let (top, height) = (node.bbox.y, node.bbox.height);
    let first = |page: &mut Page, line: Option<[usize; 3]>| {
        if page.first.is_none_or(|first| top < first.0) {
            page.first = Some((top, height, line));
        }
    };
    match &node.node_type {
        RenderNodeType::Body { .. } => page.bottom = top + height,
        RenderNodeType::FootnoteArea => {
            page.bottom = page.bottom.min(top);
            return;
        }
        RenderNodeType::Header | RenderNodeType::Footer => return,
        RenderNodeType::TextLine(line) if in_body => {
            page.content = page.content.max(top + height);
            if let (Some(section), Some(para)) = (line.section_index, line.para_index) {
                let line = line.line_index.unwrap_or(0) as usize;
                first(page, Some([section, para, line]));
            }
        }
        RenderNodeType::Table(table) => {
            page.content = page.content.max(top + height);
            first(page, None);
            if let (Some(section), Some(para), Some(object)) =
                (table.section_index, table.para_index, table.control_index)
            {
                let first_row = (node.children.iter())
                    .filter(|cell| {
                        matches!(&cell.node_type, RenderNodeType::TableCell(cell) if cell.row == 0)
                    })
                    .map(|cell| cell.bbox.y + cell.bbox.height)
                    .fold(top, f64::max);
                (page.tables).push(([section, para, object], top + height, first_row));
            }
            return;
        }
        RenderNodeType::Image(picture) => {
            page.content = page.content.max(top + height);
            if let (Some(section), Some(para)) = (picture.section_index, picture.para_index) {
                page.pictures.push(([section, para], height));
            }
        }
        RenderNodeType::Group(_) | RenderNodeType::Rectangle(_) => {
            page.content = page.content.max(top + height);
        }
        _ => {}
    }
    for child in &node.children {
        read(child, in_body, page);
    }
}

/// The pages that end although the first line of the next page has more than enough space on them: page, paragraph, space.
fn early_ends(doc: &DocumentCore) -> Vec<(usize, usize, i32)> {
    let pages: Vec<Page> = (0..doc.page_count())
        .map(|number| {
            let mut page = Page::default();
            read(
                &doc.build_page_render_tree(number).unwrap().root,
                false,
                &mut page,
            );
            page
        })
        .collect();
    let mut found = Vec::new();
    for (number, two) in pages.windows(2).enumerate() {
        let Some((top, height, Some([section, para, line]))) = two[1].first else {
            continue;
        };
        let paragraphs = &doc.document().sections[section].paragraphs;
        // A table of the same paragraph is on the page of its first line. If it can split, its first row is enough.
        let line_height = height;
        let height = (two[1].tables.iter())
            .filter(|(place, ..)| line == 0 && place[..2] == [section, para])
            .map(
                |(place, all, first_row)| match &paragraphs[para].controls[place[2]] {
                    Control::Table(table) if table.page_break != TablePageBreak::None => {
                        first_row - top
                    }
                    _ => all - top,
                },
            )
            .fold(height, f64::max);
        // A picture of a paragraph above starts the page if it has no space on the page before.
        let height = (two[1].pictures.iter())
            .filter(|(place, _)| place[0] == section && place[1] < para)
            .map(|(_, picture)| picture + height)
            .fold(height, f64::max);
        // The paragraph, or the one before it, can ask for a page start.
        let attribute = |para: usize| {
            let shapes = &doc.document().doc_info.para_shapes;
            shapes[usize::from(paragraphs[para].para_shape_id)].attr1
        };
        let asked = line == 0
            && (para == 0
                || paragraphs[para].column_type != ColumnBreakType::None
                || attribute(para) >> 19 & 1 == 1
                || attribute(para - 1) >> 17 & 1 == 1);
        let space = two[0].bottom - two[0].content;
        if !asked && space > (3.0 * line_height + 60.0).max(height) {
            found.push((number, para, space as i32));
        }
    }
    found
}

fn new_lines(doc: &mut DocumentCore) {
    let paragraphs = &doc.document().sections[0].paragraphs;
    let para = (paragraphs.iter())
        .position(|para| para.controls.is_empty())
        .unwrap();
    for _ in 0..5 {
        doc.split_paragraph_native(0, para, 0, None).unwrap();
    }
}

fn a_deletion(doc: &mut DocumentCore) {
    let paragraphs = &doc.document().sections[0].paragraphs;
    let para = (paragraphs.windows(6))
        .position(|six| {
            (six.iter())
                .all(|para| para.controls.is_empty() && para.column_type == ColumnBreakType::None)
        })
        .unwrap();
    doc.delete_range_native(0, para, 0, para + 5, 0, None)
        .unwrap();
}

fn check(edit: fn(&mut DocumentCore), documents: &[&str]) {
    for name in documents {
        let name = format!("samples/{name}");
        let mut doc = DocumentCore::from_bytes(&std::fs::read(&name).unwrap()).unwrap();
        let (before, hidden_before) = (early_ends(&doc), hidden(&doc, true));
        edit(&mut doc);
        let after = early_ends(&doc);
        assert!(
            after.len() <= before.len(),
            "{name}: {before:?} -> {after:?}"
        );
        assert_eq!(more(&hidden_before, &hidden(&doc, true)), 0, "{name}");
    }
}

#[test]
fn new_lines_in_notices_and_forms() {
    check(
        new_lines,
        &[
            "issue10202/gne_bid_notice_qr_underline.hwp",
            "public/21_2027 서울리빙디자인페어 모집 공고문_재공고.hwp",
            "public/21_2027 서울리빙디자인페어 모집 공고문_재공고.hwpx",
            "public/25_2027년 그린바이오 선도기업 육성 지원계획.hwp",
            "public/25_2027년 그린바이오 선도기업 육성 지원계획.hwpx",
            "issue5699/16758113_pruning_forms.hwp",
            "issue9040/1371000-policy-research-application.hwp",
        ],
    );
}

#[test]
fn new_lines_in_reports_and_press_releases() {
    check(
        new_lines,
        &[
            "hwpx/korean-public-institutions/mogef-youth-dialogue-2026.hwpx",
            "hwpx/korean-public-institutions/moe-university-innovation-brief-2025.hwpx",
            "hwpx/korean-public-institutions/nihhs-cabbage-storage-2025.hwpx",
            "issue6797/156160455-social-pig-farm-income.hwp",
            "issue7235/156086935_none_image_fill.hwp",
            "issue8652/1740000-201700020_legislation_interim_summary.hwp",
            "issue6718/27469-child-allowance-retroactive-support.hwp",
            "docs1095/10607.hwp",
            "HWP5-nopassword-123456.hwpx",
        ],
    );
}

#[test]
fn a_deletion_in_notices_and_laws() {
    check(
        a_deletion,
        &[
            "public/01_(중소벤처기업부_공고_제2026-710호)_2027년_소상공인_고용보험료_지원사업_공고.hwp",
            "public/05_2027년_「중소기업_스마트서비스_지원」_사업_주관기관_모집_공고.hwp",
            "public/05_2027년_「중소기업_스마트서비스_지원」_사업_주관기관_모집_공고.hwpx",
            "public/21_2027 서울리빙디자인페어 모집 공고문_재공고.hwpx",
            "hwpx/korean-public-institutions/gumi-public-work-notice-2026.hwpx",
            "issue6973/83818-appraisal-rules-amendment.hwpx",
            "issue6060/30307_local_service_reform.hwp",
            "issue6542/156678235_mid_para_vpos_rewind.hwp",
        ],
    );
}

#[test]
fn a_deletion_in_reports_and_press_releases() {
    check(
        a_deletion,
        &[
            "hwpx/korean-public-institutions/nas-field-mechanization-2024.hwpx",
            "hwpx/korean-public-institutions/mafra-cattle-levy-audit-2026.hwpx",
            "hwpx/korean-public-institutions/mogef-family-announcement-2026.hwpx",
            "issue6929/148776468_search_ad_terms_press_release.hwp",
            "issue6921/148733091-briefing-stenographic-record.hwp",
            "issue5724/2689441_wmf_contents_ole.hwp",
            "issue8596/policy_committee_agenda.hwp",
            "issue6140/156462405_smart_expo.hwp",
        ],
    );
}

/// Programs that change a file and keep the old places of its lines leave old page starts in it. Hancom's program does
/// not use them. The last document has page starts with a reason: a picture with a fixed place fills the page above.
#[test]
fn a_file_with_old_page_starts_opens_with_the_pages_of_hancom() {
    for (name, pages) in [
        ("samples/20250130-hongbo_saved.hwp", 4),
        ("samples/honbo-save.hwp", 4),
        (
            "tests/fixtures/edited/12_2027년_모두의_창업_프로젝트_멘토기관_모집_수정공고.hwpx",
            15,
        ),
        (
            "tests/fixtures/edited/156457624_210622 7월부터 해외직구 구매대행업체 등록제 시행.hwp",
            6,
        ),
        (
            "tests/fixtures/edited/16_북극항로_추진발전시스템_안전환경_실증사업_공고.hwp",
            52,
        ),
        (
            "samples/issue6782/1480000-201900042-chemical-labeling-standards.hwp",
            103,
        ),
    ] {
        let doc = DocumentCore::from_bytes(&std::fs::read(name).unwrap()).unwrap();
        assert_eq!(doc.page_count(), pages, "{name}");
    }
}

/// A picture above its paragraph moves the first line down. After an edit, the page counts this height too. If the
/// picture goes to the next page and the text stays, the line stays below the text above it. Before, the last lines of
/// these pages were below the paper.
#[test]
fn a_page_counts_the_picture_above_a_paragraph() {
    let name = "samples/issue8688/1079930-202300001_simgyeol_report.hwp";
    let data = std::fs::read(name).unwrap();
    let before = hidden(&DocumentCore::from_bytes(&data).unwrap(), true);
    for (para, lines) in [(59, 14), (139, 26), (869, 3), (871, 3), (900, 14)] {
        let mut doc = DocumentCore::from_bytes(&data).unwrap();
        for _ in 0..lines {
            doc.split_paragraph_native(1, para, 0, None).unwrap();
        }
        let after = hidden(&doc, true);
        assert_eq!(more(&before, &after), 0, "{lines} new lines at {para}");
    }
}

/// A paragraph has a table on its first line and a picture on its second line. The second line starts a page in the file.
/// If an edit brings both to one page, the picture is directly below the table. Before, the height of the table counted
/// two times.
#[test]
fn a_picture_is_directly_below_the_table_of_its_paragraph() {
    fn places(node: &RenderNode, found: &mut Vec<(bool, f64, f64)>) {
        let (top, bottom) = (node.bbox.y, node.bbox.y + node.bbox.height);
        match &node.node_type {
            RenderNodeType::Table(table) if table.para_index == Some(149) => {
                found.push((true, top, bottom))
            }
            RenderNodeType::Image(image) if image.para_index == Some(149) => {
                found.push((false, top, bottom))
            }
            _ => node.children.iter().for_each(|child| places(child, found)),
        }
    }
    let data = std::fs::read("samples/2025년 기부·답례품 실적 지자체 보고서_양식.hwpx").unwrap();
    let mut doc = DocumentCore::from_bytes(&data).unwrap();
    for _ in 3..=14 {
        doc.delete_table_row_native(0, 117, 0, 3).unwrap();
    }
    let mut found = Vec::new();
    places(&doc.build_page_render_tree(16).unwrap().root, &mut found);
    found.sort_by(|one, other| one.1.total_cmp(&other.1));
    let &[(true, _, end_of_table), (false, picture, _)] = &found[..] else {
        panic!("the table and the picture are not on page 17: {found:?}");
    };
    let gap = picture - end_of_table;
    assert!(
        (0.0..20.0).contains(&gap),
        "{gap} px between the table and the picture"
    );
}
