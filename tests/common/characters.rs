// Numbers, signs, emojis and the letters of many languages, and a function that writes them in an existing document: in its
// text, its cells, its tables in cells, its captions, its text boxes and its notes.
use rhwp::model::control::Control;
use rhwp::model::paragraph::Paragraph;
use rhwp::model::shape::ShapeObject;
use rhwp::DocumentCore;

pub const TEXTS: [(&str, &str); 33] = [
    (
        "amounts",
        "1,234,567.89 ₩12,000,000 $0.05 -3.5% +7 (1,000) 99.99%",
    ),
    (
        "dates and times",
        "2027.01.01. 2027-01-01 23:59:59 1/2 02-1234-5678",
    ),
    (
        "small and large",
        "0.000001 1e-9 3.14159265358979 18446744073709551615",
    ),
    ("signs for numbers", "① ② ⑳ ⑴ ⒈ Ⅳ ⅳ ½ ¼ ¾ 10³ H₂O ㈠ ㊀"),
    ("wide digits", "０１２３４５６７８９ １，２３４．５"),
    (
        "digits of other scripts",
        "٠١٢٣٤٥٦٧٨٩ ०१२३४५६७८९ ๐๑๒๓๔๕๖๗๘๙ 一二三四五六七八九十",
    ),
    (
        "keyboard",
        r##"! " # $ % & ' ( ) * + , - . / : ; < = > ? @ [ \ ] ^ _ ` { | } ~"##,
    ),
    (
        "punctuation",
        "「」『』【】〈〉《》〔〕、。· … — – ‘’ “” ※ § ¶ † ‡ • ‰ ′ ″ ¡ ¿ « »",
    ),
    ("money", "₩ $ € £ ¥ ¢ ₹ ₽ ₫ ₿"),
    (
        "mathematics",
        "± × ÷ ≤ ≥ ≠ ≈ ≡ ∞ ∑ ∏ ∫ √ ∂ ∆ ∇ ∈ ∉ ⊂ ∪ ∩ ∧ ∨ ∴ ∵ ∠ ⊥ ° µ π",
    ),
    (
        "arrows and shapes",
        "← ↑ → ↓ ↔ ⇒ ⇔ ■ □ ▲ △ ▼ ▽ ● ○ ◎ ◆ ◇ ★ ☆ ☎ ☞ ♠ ♥ ♣ ♪ ✓ ✔ ✗ ☑ ☐",
    ),
    (
        "units",
        "㎡ ㎥ ㎏ ㎜ ㎝ ㎞ ㎖ ㎎ ℃ ℉ Ω ㏊ ㏄ № ℡ ™ © ® ㈜ ㉠ ㉮",
    ),
    ("lines", "─ │ ┌ ┐ └ ┘ ├ ┤ ┬ ┴ ┼ ━ ┃ ▀ ▄ █ ░ ▒ ▓"),
    ("one code", "😀 😂 👍 🎉 🚀 🔥 💡 📈 📎 🙏 ❤ ⚠ ✅ ❌ ⭐"),
    ("several codes", "👍🏽 👨‍👩‍👧‍👦 👩🏻‍💻 🏳️‍🌈 ❤️ ⚠️ 1️⃣ #️⃣"),
    ("flags", "🇰🇷 🇺🇸 🇯🇵 🇪🇺"),
    ("Korean", "다람쥐 헌 쳇바퀴에 타고파. 값싼 닭, 넓다, 훑고"),
    ("single Korean letters", "ㄱㄴㄷㄹ ㅏㅑㅓㅕ ㄳ ㅄ ㅢ ㆍ"),
    ("old Korean", "ᄒᆞᆫ글 나랏〮말〯ᄊᆞ미"),
    ("Chinese", "計劃書 计划书 漢字 韓國 國務會議 𠮷野家"),
    ("Japanese", "提案書の概要、カタカナ、ひらがな。ｶﾀｶﾅ ー"),
    (
        "French and German",
        "é è ê ç ï œ Œ ß ä ö ü Ä Ö Ü Straße façade",
    ),
    (
        "Polish and Czech",
        "Zażółć gęślą jaźń. Příliš žluťoučký kůň",
    ),
    ("Turkish", "İstanbul ığdır şöğüç Ğ"),
    ("Vietnamese", "Đề xuất dự án: Việt Nam, Nguyễn, ữ ợ ẵ"),
    (
        "accents as own codes",
        "e\u{301} a\u{308} n\u{303} o\u{302}\u{323}",
    ),
    ("Greek", "Ελληνικά Ωμέγα ΐ ΰ αβγδε"),
    (
        "Russian and Ukrainian",
        "Предложение проекта, Ёлка, ґанок їжак",
    ),
    ("Arabic and Urdu", "مقترح المشروع ١٢٣ پاکستان"),
    ("Hebrew", "הצעת פרויקט שלום"),
    ("Hindi and Bengali", "परियोजना प्रस्ताव প্রকল্প প্রস্তাব"),
    ("Thai", "ข้อเสนอโครงการ ผู้ที่ น้ำ"),
    (
        "Hancom's own signs",
        "\u{f02b1}\u{f02b2} \u{f0288} \u{f0852}",
    ),
];

/// What a person does with a selection.
const LOOKS: [(&str, &str); 7] = [
    ("bold", r#"{"bold":true}"#),
    ("italic", r#"{"italic":true}"#),
    (
        "underline",
        r#"{"underline":true,"underlineType":"Bottom"}"#,
    ),
    ("strikethrough", r#"{"strikethrough":true}"#),
    ("color", r##"{"textColor":"#c00000"}"##),
    ("larger", r#"{"fontSize":2000}"#),
    ("smaller", r#"{"fontSize":700}"#),
];

const CAPTION: usize = 65534;

/// A paragraph: the section, the paragraph, then the control, the cell and the paragraph for each level, and its length.
type Place = (usize, usize, Vec<(usize, usize, usize)>, usize);

/// The kinds of places where a person writes: text, cells, tables in cells, captions, text boxes and notes.
const KINDS: [&str; 6] = [
    "text",
    "cell",
    "table in a cell",
    "caption",
    "text box",
    "note",
];

fn places(doc: &DocumentCore) -> [Vec<Place>; 6] {
    let mut found: [Vec<Place>; 6] = Default::default();
    for (section, content) in doc.document().sections.iter().enumerate() {
        for (para, paragraph) in content.paragraphs.iter().enumerate() {
            let length = paragraph.text.chars().count();
            if length > 0 {
                found[0].push((section, para, Vec::new(), length));
            }
            below(&mut found, (section, para), paragraph, &mut Vec::new());
        }
    }
    found
}

fn below(
    found: &mut [Vec<Place>; 6],
    (section, para): (usize, usize),
    paragraph: &Paragraph,
    path: &mut Vec<(usize, usize, usize)>,
) {
    let mut list = |kind: usize, control, cell, paragraphs: &[Paragraph], path: &mut Vec<_>| {
        for (index, inner) in paragraphs.iter().enumerate() {
            let length = inner.text.chars().count();
            path.push((control, cell, index));
            if length > 0 {
                found[kind].push((section, para, path.clone(), length));
            }
            if kind != 3 && kind != 5 {
                below(found, (section, para), inner, path);
            }
            path.pop();
        }
    };
    for (number, control) in paragraph.controls.iter().enumerate() {
        match control {
            Control::Table(table) => {
                let kind = if path.is_empty() { 1 } else { 2 };
                for (cell, content) in table.cells.iter().enumerate() {
                    list(kind, number, cell, &content.paragraphs, path);
                }
                if let Some(caption) = &table.caption {
                    list(3, number, CAPTION, &caption.paragraphs, path);
                }
            }
            Control::Shape(shape) if !matches!(**shape, ShapeObject::Group(_)) => {
                if let Some(text) = shape
                    .drawing()
                    .and_then(|drawing| drawing.text_box.as_ref())
                {
                    list(4, number, 0, &text.paragraphs, path);
                }
            }
            Control::Footnote(note) if path.is_empty() => {
                list(5, number, 0, &note.paragraphs, path)
            }
            _ => {}
        }
    }
}

/// Writes each text in the middle of one paragraph. The texts go to all kinds of places that the document has, and `first`
/// selects the kind of the first one. Gives what it wrote, and where.
pub fn write_all(doc: &mut DocumentCore, first: usize) -> Vec<String> {
    let found = places(doc);
    let kinds: Vec<usize> = (0..KINDS.len())
        .filter(|&kind| !found[kind].is_empty())
        .collect();
    let mut done = Vec::new();
    if kinds.is_empty() {
        return done;
    }
    doc.begin_batch_native().unwrap();
    for (number, (name, text)) in TEXTS.iter().enumerate() {
        let kind = kinds[(first + number) % kinds.len()];
        let places = &found[kind];
        let (section, para, path, length) = &places[number * places.len() / TEXTS.len()];
        let (section, para, middle) = (*section, *para, length / 2);
        let answer = match (kind, path.as_slice()) {
            (0, _) => doc.insert_text_native(section, para, middle, text),
            (5, &[(control, _, inner)]) => {
                doc.insert_text_in_footnote_native(section, para, control, inner, middle, text)
            }
            _ => doc.insert_text_in_cell_by_path(section, para, path, middle, text),
        };
        if answer.is_ok() {
            done.push(format!(
                "{name} in a {} {section}/{para} {path:?}",
                KINDS[kind]
            ));
        }
    }
    doc.end_batch_native().unwrap();
    done
}

/// Gives each look to a part of one paragraph in the text and of one in a cell.
pub fn format_all(doc: &mut DocumentCore) -> Vec<String> {
    let mut found = places(doc);
    let mut done = Vec::new();
    for (kind, places) in found.iter_mut().enumerate().take(3) {
        // A part of a longer paragraph, because a person selects words.
        places.retain(|place| place.3 > 20 && place.2.len() < 2);
        for (number, (name, look)) in LOOKS.iter().enumerate() {
            let Some((section, para, path, _)) = places.get(number * places.len() / LOOKS.len())
            else {
                continue;
            };
            let answer = match path.as_slice() {
                [] => doc.apply_char_format_native(*section, *para, 3, 20, look),
                &[(control, cell, inner), ..] => doc.apply_char_format_in_cell_native(
                    *section, *para, control, cell, inner, 3, 20, look,
                ),
            };
            if answer.is_ok() {
                done.push(format!(
                    "{name} in a {} {section}/{para} {path:?}",
                    KINDS[kind]
                ));
            }
        }
    }
    done
}
