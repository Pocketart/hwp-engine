//! HWPX 파서 공통 유틸리티 함수
//!
//! header.rs, section.rs 등에서 공통으로 사용하는 XML 파싱 헬퍼.

use std::borrow::Cow;

use quick_xml::events::attributes::Attribute;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use super::HwpxError;

/// XML 이름을 바이트 태그 비교에 쓰기 위한 공통 입력 경계.
///
/// quick-xml 0.42부터 이벤트 이름이 UTF-8 문자열이므로, 기존 HWPX 파서의 바이트
/// 태그 매치 계약은 이 경계에서만 유지한다. 테스트의 바이트 리터럴도 계속 받는다.
pub trait XmlNameBytes {
    fn xml_name_bytes(&self) -> &[u8];
}

impl XmlNameBytes for str {
    fn xml_name_bytes(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl XmlNameBytes for [u8] {
    fn xml_name_bytes(&self) -> &[u8] {
        self
    }
}

impl<const N: usize> XmlNameBytes for [u8; N] {
    fn xml_name_bytes(&self) -> &[u8] {
        self
    }
}

/// XML 네임스페이스 접두사를 제거하고 로컬 이름만 반환
/// 예: b"hp:p" → b"p", b"tbl" → b"tbl"
pub fn local_name<T: XmlNameBytes + ?Sized>(name: &T) -> &[u8] {
    let name = name.xml_name_bytes();
    if let Some(pos) = name.iter().position(|&b| b == b':') {
        &name[pos + 1..]
    } else {
        name
    }
}

/// The place of a short text in a long one. It is many times faster than `str::find`, thus a parser can use it to find out
/// whether it must read a file again.
pub(crate) fn find_text(text: &str, wanted: &str) -> Option<usize> {
    memchr::memmem::find(text.as_bytes(), wanted.as_bytes())
}

/// How many names [`Attributes`] compares. A tag with more attributes is not from Hancom, and the library reads the rest.
const COMPARED_NAMES: usize = 32;

/// The attributes of a tag. It leaves out an attribute that is not complete, and a name that the tag already had.
///
/// The library compares each name with all earlier names, which was a tenth of the time to read a file. This type compares
/// a short hash of the names instead.
pub struct Attributes<'a> {
    tag: &'a BytesStart<'a>,
    rest: quick_xml::events::attributes::Attributes<'a>,
    hashes: [u16; COMPARED_NAMES],
    read: usize,
}

/// Read the attributes of a tag.
pub fn attributes<'a>(tag: &'a BytesStart<'a>) -> Attributes<'a> {
    let mut rest = tag.attributes();
    rest.with_checks(false);
    Attributes {
        tag,
        rest,
        hashes: [0; COMPARED_NAMES],
        read: 0,
    }
}

impl<'a> Iterator for Attributes<'a> {
    type Item = Attribute<'a>;

    fn next(&mut self) -> Option<Attribute<'a>> {
        while self.read < COMPARED_NAMES {
            let place = self.read;
            let Ok(attribute) = self.rest.next()? else {
                self.leave_to_the_library();
                break;
            };
            self.read += 1;
            let name = attribute.key.as_ref();
            let hash = name.bytes().fold(1u16, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(byte.into())
            });
            let seen = self.hashes[..place].contains(&hash) && self.has_before(name, place);
            self.hashes[place] = hash;
            if self.read == COMPARED_NAMES {
                self.leave_to_the_library();
            }
            if !seen {
                return Some(attribute);
            }
        }
        self.rest.by_ref().flatten().next()
    }
}

impl Attributes<'_> {
    /// Let the library read the rest of the tag. It has a set for many names, thus a tag with thousands of them takes no
    /// quadratic time. It also knows the name of an attribute with a faulty value.
    fn leave_to_the_library(&mut self) {
        self.rest = self.tag.attributes();
        self.rest.by_ref().take(self.read).for_each(drop);
        self.read = COMPARED_NAMES;
    }

    /// Whether one of the first attributes of the tag has this name.
    fn has_before(&self, name: &str, place: usize) -> bool {
        let mut earlier = self.tag.attributes();
        earlier
            .with_checks(false)
            .take(place)
            .flatten()
            .any(|attribute| attribute.key.as_ref() == name)
    }
}

/// The value of an attribute without XML escapes, for example `R&D` for `R&amp;D`.
///
/// The model has the plain text, and only the writer adds escapes. If this step were missing, each save would escape
/// the text again. An unknown entity stays as it is. A value without `&` needs no copy, as each number and name.
pub fn attr_text<'a>(attr: &'a Attribute) -> Cow<'a, str> {
    let raw = attr.value.as_ref();
    quick_xml::escape::unescape(raw).unwrap_or(Cow::Borrowed(raw))
}

/// The text of [`attr_text`] as a value that its caller can keep.
pub fn attr_str(attr: &Attribute) -> String {
    attr_text(attr).into_owned()
}

/// 속성 값이 특정 문자열과 일치하는지 확인 (비교용)
pub fn attr_eq(attr: &quick_xml::events::attributes::Attribute, val: &str) -> bool {
    attr.value.as_ref() == val
}

pub fn parse_u8(attr: &Attribute) -> u8 {
    attr_text(attr).parse().unwrap_or(0)
}

pub fn parse_i8(attr: &Attribute) -> i8 {
    attr_text(attr).parse().unwrap_or(0)
}

pub fn parse_u16(attr: &Attribute) -> u16 {
    attr_text(attr).parse().unwrap_or(0)
}

pub fn parse_i16(attr: &Attribute) -> i16 {
    attr_text(attr).parse().unwrap_or(0)
}

pub fn parse_u32(attr: &Attribute) -> u32 {
    attr_text(attr).parse().unwrap_or(0)
}

pub fn parse_i32(attr: &Attribute) -> i32 {
    attr_text(attr).parse().unwrap_or(0)
}

/// HWPX는 음수 HWPUNIT 값을 unsigned 32-bit decimal 문자열로 저장하는 경우가 있다.
///
/// 예: `4294964867`은 HWP5 little-endian 필드에서 `0xfffff683`, 즉 signed `-2429`이다.
/// 일반 `i32::parse`는 이 값을 overflow로 실패하므로, 먼저 i32를 시도하고 실패하면
/// u32로 읽어 wrapping cast 한다.
pub fn parse_i32_wrapping(attr: &Attribute) -> i32 {
    let s = attr_text(attr);
    if let Ok(v) = s.parse::<i32>() {
        return v;
    }
    if let Ok(v) = s.parse::<u32>() {
        return v as i32;
    }
    0
}

/// "#RRGGBB" → 0x00BBGGRR, "#AARRGGBB" → 0xAABBGGRR (alpha 보존)
pub fn parse_color(attr: &Attribute) -> u32 {
    parse_color_str(&attr_text(attr))
}

/// 색상 문자열을 HWP ColorRef로 변환
pub fn parse_color_str(s: &str) -> u32 {
    if s == "none" || s.is_empty() {
        return 0xFFFFFFFF; // 투명/없음
    }
    let hex = s.trim_start_matches('#');
    if hex.len() == 6 {
        // RRGGBB → 0x00BBGGRR
        if let Ok(v) = u32::from_str_radix(hex, 16) {
            let r = (v >> 16) & 0xFF;
            let g = (v >> 8) & 0xFF;
            let b = v & 0xFF;
            return b << 16 | g << 8 | r;
        }
    } else if hex.len() == 8 {
        // AARRGGBB → 0xAABBGGRR (alpha 보존)
        if let Ok(v) = u32::from_str_radix(hex, 16) {
            let a = (v >> 24) & 0xFF;
            let r = (v >> 16) & 0xFF;
            let g = (v >> 8) & 0xFF;
            let b = v & 0xFF;
            return a << 24 | b << 16 | g << 8 | r;
        }
    }
    0x00000000 // 검정
}

thread_local! {
    /// 지금 읽는 패키지가 채우기·선 `alpha`를 0.0~1.0 비율로 쓴 예전 rhwp 저장본인가.
    static HWPX_RATIO_ALPHA: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `parse_hwpx`가 header·구역을 읽는 동안 예전 rhwp 비율 `alpha` 해석을 세운다.
pub(crate) struct RatioAlphaGuard(bool);

impl RatioAlphaGuard {
    pub(crate) fn set(active: bool) -> Self {
        Self(HWPX_RATIO_ALPHA.with(|c| c.replace(active)))
    }
}

impl Drop for RatioAlphaGuard {
    fn drop(&mut self) {
        HWPX_RATIO_ALPHA.with(|c| c.set(self.0));
    }
}

/// 구버전 rhwp는 완전 투명한 채움을 정수 `1`로 썼다. 한컴에서 같은 값은 1/255이므로
/// 구버전 표지 또는 사용자의 명시적 복원 요청이 있는 패키지에만 적용한다.
pub fn parse_fill_alpha_byte(raw: &str) -> Option<u8> {
    if raw.trim() == "1" && HWPX_RATIO_ALPHA.with(|c| c.get()) {
        return Some(255);
    }
    parse_alpha_byte(raw)
}

/// 한컴의 0~255 정수와 이전 저장기가 쓴 소수점 있는 비율을 읽는다.
pub fn parse_alpha_byte(raw: &str) -> Option<u8> {
    let raw = raw.trim();
    let value = raw.parse::<f64>().ok().filter(|v| v.is_finite())?;
    Some(if raw.contains('.') {
        (value.clamp(0.0, 1.0) * 255.0).round() as u8
    } else {
        value.clamp(0.0, 255.0).round() as u8
    })
}

/// 속성 값을 bool로 파싱 ("true", "1" → true)
pub fn parse_bool(attr: &Attribute) -> bool {
    matches!(attr_text(attr).as_ref(), "true" | "1")
}

/// OWPML `winBrush/@hatchStyle`을 HWP 무늬 번호(0~5)로 변환한다.
///
/// 대응은 한컴이 같은 HWP를 HWPX로 저장한 결과를 따른다([`HatchStyle`]).
/// HWPX에서 hatchStyle이 생략되면 무늬없음이므로 호출자는 기본값으로 `-1`을 사용한다.
pub fn parse_hatch_style(value: &str) -> Option<i32> {
    crate::model::style::HatchStyle::from_owpml_name(value).map(|hatch| hatch.pattern_type())
}

/// OWPML gradient type 값을 HWP5 gradient kind 값으로 변환한다.
pub fn parse_gradient_type(value: &str) -> i16 {
    match value {
        "LINEAR" => 1,
        "RADIAL" => 2,
        "CONICAL" => 3,
        "SQUARE" => 4,
        _ => value.parse().unwrap_or(0),
    }
}

/// XML 요소를 자식 포함하여 건너뛰기 (깊이 추적)
pub fn skip_element(reader: &mut Reader<&[u8]>, _end_tag: &[u8]) -> Result<(), HwpxError> {
    let mut depth = 1u32;
    loop {
        match reader.read_event() {
            Ok(Event::Start(_)) => {
                depth += 1;
            }
            Ok(Event::End(_)) => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(HwpxError::XmlError(format!("skip: {}", e))),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_has_each_attribute_one_time() {
        let read = |xml: &str| {
            let tag = BytesStart::from_content(xml, 1);
            let ours: Vec<(String, String)> = attributes(&tag)
                .map(|a| (a.key.as_ref().to_string(), attr_str(&a)))
                .collect();
            let of_the_library: Vec<(String, String)> = tag
                .attributes()
                .flatten()
                .map(|a| (a.key.as_ref().to_string(), attr_str(&a)))
                .collect();
            assert_eq!(ours, of_the_library, "{xml}");
            ours.len()
        };
        assert_eq!(read(r#"p id="1" id="2" style="R&amp;D""#), 2);
        assert_eq!(read(r#"p id=1 style="3" id = '2' id"#), 1);
        // "Aa" and "BB" have the same hash.
        assert_eq!(read(r#"p Aa="1" BB="2" Aa="3" BB="4""#), 2);
        for count in [COMPARED_NAMES - 1, COMPARED_NAMES, 3 * COMPARED_NAMES] {
            let names: String = (0..count).map(|i| format!(r#" n{i}="{i}""#)).collect();
            assert_eq!(read(&format!(r#"p{names}{names}"#)), count);
        }
    }

    #[test]
    fn a_value_without_escapes_is_not_copied() {
        let tag = BytesStart::from_content(r##"p a="-12" b="R&amp;D" c="&none;""##, 1);
        let values: Vec<_> = attributes(&tag).collect();
        assert!(matches!(attr_text(&values[0]), Cow::Borrowed("-12")));
        assert_eq!(parse_i16(&values[0]), -12);
        assert_eq!(attr_text(&values[1]), "R&D");
        assert_eq!(attr_text(&values[2]), "&none;");
    }

    #[test]
    fn test_local_name() {
        assert_eq!(local_name(b"hp:p"), b"p");
        assert_eq!(local_name(b"tbl"), b"tbl");
        assert_eq!(local_name(b"hh:charPr"), b"charPr");
    }

    #[test]
    fn test_parse_color_str() {
        assert_eq!(parse_color_str("#FF0000"), 0x000000FF); // 빨강 → R=FF → BGR=0000FF
        assert_eq!(parse_color_str("#00FF00"), 0x0000FF00); // 초록
        assert_eq!(parse_color_str("#0000FF"), 0x00FF0000); // 파랑
        assert_eq!(parse_color_str("#000000"), 0x00000000); // 검정
        assert_eq!(parse_color_str("none"), 0xFFFFFFFF); // 투명
    }

    #[test]
    fn test_parse_color_str_with_alpha() {
        // AARRGGBB → 0xAABBGGRR (alpha 보존)
        assert_eq!(parse_color_str("#80FF0000"), 0x800000FF);
        assert_eq!(parse_color_str("#FF000000"), 0xFF000000); // 상위 바이트 비제로 → 채우기 없음
        assert_eq!(parse_color_str("#00FF0000"), 0x000000FF); // alpha=00 → 동일
    }

    #[test]
    fn test_parse_hatch_style() {
        // 한컴 2024가 무늬 0~5인 HWP를 HWPX로 저장한 값 (#8978)
        assert_eq!(parse_hatch_style("HORIZONTAL"), Some(0));
        assert_eq!(parse_hatch_style("VERTICAL"), Some(1));
        assert_eq!(parse_hatch_style("SLASH"), Some(2));
        assert_eq!(parse_hatch_style("BACK_SLASH"), Some(3));
        assert_eq!(parse_hatch_style("CROSS"), Some(4));
        assert_eq!(parse_hatch_style("CROSS_DIAGONAL"), Some(5));
        assert_eq!(parse_hatch_style(""), None);
    }
}
