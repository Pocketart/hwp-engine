//! English text for the command line.
//!
//! rhwp writes its help and error texts in Korean, in many files that it changes often. This module translates a text at
//! the moment when the program prints it, so those files stay the same and a merge stays easy. `english.txt` has the
//! texts. A text that is not there stays Korean. JSON and the content of documents never pass through here.
//!
//! `RHWP_LANG=ko` prints the Korean texts. The tests of rhwp need them, so `.cargo/config.toml` sets it for `cargo test`.

use std::collections::HashMap;
use std::sync::OnceLock;

struct Texts {
    /// A complete text and its translation.
    exact: HashMap<&'static str, &'static str>,
    /// Texts with `{}` for the parts that change. The most exact one is first.
    patterns: Vec<(Vec<&'static str>, Vec<&'static str>)>,
    /// Words for the names in brackets, such as `<파일.hwp>`. The longest one is first.
    words: Vec<(&'static str, &'static str)>,
}

fn texts() -> &'static Texts {
    static TEXTS: OnceLock<Texts> = OnceLock::new();
    TEXTS.get_or_init(|| {
        let mut texts = Texts {
            exact: HashMap::new(),
            patterns: Vec::new(),
            words: Vec::new(),
        };
        let mut part = "";
        for line in include_str!("english.txt").lines() {
            match line.split_once('\t') {
                None => part = line,
                Some((korean, english)) if part == "# texts" => {
                    texts.exact.insert(korean, english);
                }
                Some((korean, english)) if part == "# patterns" => texts
                    .patterns
                    .push((korean.split("{}").collect(), english.split("{}").collect())),
                Some(word) => texts.words.push(word),
            }
        }
        texts
    })
}

/// Whether the program prints English.
pub(crate) fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("RHWP_LANG").map_or(true, |lang| lang != "ko"))
}

/// Whether a text has Korean syllables (U+AC00 to U+D7A3).
pub(crate) const fn is_korean(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if matches!(bytes[i], 0xEB | 0xEC)
            || (bytes[i] == 0xEA && bytes[i + 1] >= 0xB0)
            || (bytes[i] == 0xED && bytes[i + 1] <= 0x9E)
        {
            return true;
        }
        i += 1;
    }
    false
}

/// The parts of `text` between the fixed parts of a pattern.
fn matches<'a>(pattern: &[&str], text: &'a str) -> Option<Vec<&'a str>> {
    let (first, rest) = pattern.split_first()?;
    let (last, middle) = rest.split_last()?;
    let mut text = text.strip_prefix(first)?;
    let mut parts = Vec::with_capacity(rest.len());
    for fixed in middle {
        let (part, after) = text.split_once(fixed)?;
        parts.push(part);
        text = after;
    }
    parts.push(text.strip_suffix(last)?);
    Some(parts)
}

/// Translates the words in `<…>` and `[…]`. Other text stays.
fn names(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(['<', '[']) {
        let close = if rest[start..].starts_with('<') {
            '>'
        } else {
            ']'
        };
        let Some(length) = rest[start..].find(close) else {
            break;
        };
        out.push_str(&rest[..start]);
        let mut name = rest[start..start + length].to_string();
        for (korean, english) in &texts().words {
            name = name.replace(korean, english);
        }
        out.push_str(&name);
        rest = &rest[start + length..];
    }
    out.push_str(rest);
    out
}

fn piece(text: &str, depth: usize) -> String {
    if !is_korean(text) {
        return text.to_string();
    }
    if let Some(english) = texts().exact.get(text) {
        return english.to_string();
    }
    if let Some(rest) = text.strip_prefix("오류: ") {
        return format!("Error: {}", piece(rest, depth));
    }
    // A part of a pattern can have its own translation. Three levels are enough for all texts.
    if depth < 3 {
        for (korean, english) in &texts().patterns {
            if let Some(parts) = matches(korean, text) {
                let mut out = english[0].to_string();
                for (part, fixed) in parts.iter().zip(&english[1..]) {
                    if *part == text {
                        out.push_str(part);
                    } else {
                        out.push_str(&piece(part, depth + 1));
                    }
                    out.push_str(fixed);
                }
                return out;
            }
        }
    }
    let named = names(text);
    if is_korean(&named) {
        text.to_string()
    } else {
        named
    }
}

/// The English text of what the program prints. Two spaces or a line break divide a text into parts, as in a table.
pub(crate) fn text(korean: String) -> String {
    if !on() || !is_korean(&korean) {
        return korean;
    }
    let mut out = String::with_capacity(korean.len());
    let mut rest = korean.as_str();
    while !rest.is_empty() {
        let end = [rest.find("  "), rest.find('\n')]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(rest.len());
        out.push_str(&piece(&rest[..end], 0));
        let after = rest[end..].trim_start_matches([' ', '\n']);
        out.push_str(&rest[end..rest.len() - after.len()]);
        rest = after;
    }
    out
}

macro_rules! eprintln {
    () => { std::eprintln!() };
    ($($arg:tt)*) => { std::eprintln!("{}", $crate::english::text(format!($($arg)*))) };
}

/// `println!` for a file that prints messages. It translates only if the text in the source is Korean, so the content of
/// a document stays as it is.
macro_rules! println_in_english {
    ($text:literal $($arg:tt)*) => {{
        const KOREAN: bool = $crate::english::is_korean($text);
        if KOREAN && $crate::english::on() {
            std::println!("{}", $crate::english::text(format!($text $($arg)*)));
        } else {
            std::println!($text $($arg)*);
        }
    }};
    ($($arg:tt)*) => { std::println!($($arg)*) };
}
pub(crate) use println_in_english as println;
