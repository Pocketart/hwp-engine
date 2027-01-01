//! The order of texts, numbers and dates for `정렬`, as in Hancom's program.

use std::cmp::Ordering;

use super::text_table::Separator;

/// How a sort compares two texts. Each kind with `Down` gives the reverse order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SortKind {
    Letters,
    LettersDown,
    Number,
    NumberDown,
    Date,
    DateDown,
    /// The numbers of the characters in Unicode.
    Code,
    CodeDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct SortOptions {
    /// Compares from the last character to the first one.
    pub backwards: bool,
    /// Compares the last consonant of a syllable first, then the vowel, then the first consonant.
    pub final_first: bool,
    /// The first year for a date with two digits for the year.
    pub first_year: i32,
    /// The year of a date that has only a month and a day.
    pub this_year: i32,
}

impl Default for SortOptions {
    fn default() -> Self {
        Self {
            backwards: false,
            final_first: false,
            first_year: 1930,
            this_year: 0,
        }
    }
}

/// A text, ready to compare. The order of the fields is the order of the comparison.
#[derive(Debug, Clone, PartialEq, PartialOrd)]
struct Place {
    /// A text without a number comes after all numbers, and a text without a date comes before all dates.
    class: u8,
    value: f64,
    letters: Vec<u32>,
    code: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct SortValue {
    place: Place,
    down: bool,
}

impl SortValue {
    pub(super) fn new(text: &str, kind: SortKind, options: &SortOptions) -> Self {
        let mut code: Vec<u32> = text.chars().map(u32::from).collect();
        let mut letters: Vec<u32> = (text.chars())
            .filter(|c| !is_between_letters(*c))
            .map(|c| letter(c, options))
            .collect();
        if options.backwards {
            code.reverse();
            letters.reverse();
        }
        let (class, value) = match kind {
            SortKind::Letters | SortKind::LettersDown => (0, 0.0),
            SortKind::Code | SortKind::CodeDown => {
                letters.clear();
                (0, 0.0)
            }
            SortKind::Number | SortKind::NumberDown => match number(text) {
                Some(number) => (1, number),
                None => (if text.trim().is_empty() { 0 } else { 2 }, 0.0),
            },
            SortKind::Date | SortKind::DateDown => {
                date(text, options).map_or((0, 0.0), |date| (1, date))
            }
        };
        let down = matches!(
            kind,
            SortKind::LettersDown | SortKind::NumberDown | SortKind::DateDown | SortKind::CodeDown
        );
        let place = Place {
            class,
            value,
            letters,
            code,
        };
        Self { place, down }
    }

    pub(super) fn compare(&self, other: &Self) -> Ordering {
        let order = self.place.partial_cmp(&other.place);
        let order = order.unwrap_or(Ordering::Equal);
        if self.down {
            order.reverse()
        } else {
            order
        }
    }
}

/// `co-op` is beside `coop`.
fn is_between_letters(c: char) -> bool {
    matches!(c, '-' | '\'')
}

/// The place of a character: the order of Unicode, but `E` and `é` are beside `e`.
fn letter(c: char, options: &SortOptions) -> u32 {
    let place = u32::from(plain_letter(c));
    if options.final_first && ('가'..='힣').contains(&c) {
        let syllable = place - 0xAC00;
        let (first, vowel, last) = (syllable / 588, syllable / 28 % 21, syllable % 28);
        return 0xAC00 + last * 21 * 19 + vowel * 19 + first;
    }
    place
}

/// A small Latin letter without its accent.
fn plain_letter(c: char) -> char {
    const ACCENTS: [(char, &str); 15] = [
        ('a', "àáâãäåāăą"),
        ('c', "çćĉċč"),
        ('d', "ďđ"),
        ('e', "èéêëēĕėęě"),
        ('g', "ĝğġģ"),
        ('i', "ìíîïĩīĭįı"),
        ('l', "ĺļľŀł"),
        ('n', "ñńņňŉ"),
        ('o', "òóôõöøōŏő"),
        ('r', "ŕŗř"),
        ('s', "śŝşš"),
        ('t', "ţťŧ"),
        ('u', "ùúûüũūŭůűų"),
        ('y', "ýÿŷ"),
        ('z', "źżž"),
    ];
    if c.is_ascii() {
        return c.to_ascii_lowercase();
    }
    let small = match c {
        'À'..='ſ' => c.to_lowercase().next().unwrap_or(c),
        _ => return c,
    };
    (ACCENTS.iter())
        .find(|(_, accents)| accents.contains(small))
        .map_or(small, |(letter, _)| *letter)
}

/// The number at the start of a text: `-5`, `1,000`, `3.5`, `₩900`, `12개`.
fn number(text: &str) -> Option<f64> {
    let is_money = |c: char| matches!(c, '$' | '₩' | '￦' | '€' | '£' | '¥' | '￥');
    let text = text.trim_start();
    let (sign, digits) = match text.strip_prefix(['-', '−']) {
        Some(rest) => (-1.0, rest),
        None => (1.0, text.strip_prefix('+').unwrap_or(text)),
    };
    let digits = digits.trim_start_matches(is_money).trim_start();
    if !digits.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let mut point = false;
    let mut plain = String::new();
    for c in digits.chars() {
        match c {
            '0'..='9' => plain.push(c),
            ',' if !point => {}
            '.' if !point => {
                point = true;
                plain.push(c);
            }
            _ => break,
        }
    }
    plain.parse::<f64>().ok().map(|n| sign * n)
}

/// The date at the start of a text, with any signs between its numbers: `2027-01-15`, `27. 1. 15.`, `01/15/2027`,
/// `20270115`, `2027년 1월`, `1월 15일`.
fn date(text: &str, options: &SortOptions) -> Option<f64> {
    let mut parts: Vec<(i32, usize)> = Vec::new();
    let mut digits = String::new();
    for c in text
        .trim_start_matches([' ', '\'', '‘', '’', '('])
        .chars()
        .chain([' '])
    {
        if c.is_ascii_digit() {
            digits.push(c);
        } else if !digits.is_empty() {
            parts.push((digits.parse().ok()?, digits.len()));
            digits.clear();
            if parts.len() == 3 {
                break;
            }
        } else if parts.is_empty() {
            return None;
        }
    }
    let full = |year: i32, digits: usize| {
        if digits > 2 {
            year
        } else {
            options.first_year + (year - options.first_year).rem_euclid(100)
        }
    };
    let (year, month, day) = match *parts.as_slice() {
        [(month, _), (day, _), (year, 4)] => (year, month, day),
        [(year, digits), (month, _), (day, _)] => (full(year, digits), month, day),
        [(year, 4), (month, _)] => (year, month, 0),
        [(month, _), (day, _)] => (options.this_year, month, day),
        [(all, 8)] => (all / 10_000, all / 100 % 100, all % 100),
        [(year, 4)] => (year, 0, 0),
        _ => return None,
    };
    let good = (0..=12).contains(&month) && (0..=31).contains(&day);
    good.then(|| f64::from(year) * 10_000.0 + f64::from(month * 100 + day))
}

/// The fields of a line.
pub(super) fn fields_of<'a>(text: &'a str, separator: &Separator, join: bool) -> Vec<&'a str> {
    let mut fields = Vec::new();
    let mut start = 0;
    let places: Vec<usize> = (text.char_indices().map(|(at, _)| at))
        .chain([text.len()])
        .collect();
    let characters: Vec<char> = text.chars().collect();
    for found in separator.find(&characters) {
        let (from, to) = (places[found.start], places[found.end]);
        if !(join && from == start) {
            fields.push(&text[start..from]);
        }
        start = to;
    }
    fields.push(&text[start..]);
    fields
}

/// 0 is the whole line. A line without this field gives an empty text.
pub(super) fn field_of<'a>(
    text: &'a str,
    field: usize,
    separator: &Separator,
    join: bool,
) -> &'a str {
    match field {
        0 => text,
        field => (fields_of(text, separator, join).get(field - 1))
            .copied()
            .unwrap_or(""),
    }
}
