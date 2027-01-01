//! Some programs write a HWPX file with other name prefixes, for example `ns0:paraHead` and not `hh:paraHead`. This is
//! correct XML. But the reader keeps some parts of the text as they are, and the writer puts them into a file that only
//! declares the usual prefixes. So these files get the usual prefixes before anything reads them.
use std::ops::Range;

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

/// The names of the format and their prefixes in all files of Hancom's program.
const USUAL: [(&str, &str); 8] = [
    ("http://www.hancom.co.kr/hwpml/2011/app", "ha"),
    ("http://www.hancom.co.kr/hwpml/2011/paragraph", "hp"),
    ("http://www.hancom.co.kr/hwpml/2016/paragraph", "hp10"),
    ("http://www.hancom.co.kr/hwpml/2011/section", "hs"),
    ("http://www.hancom.co.kr/hwpml/2011/core", "hc"),
    ("http://www.hancom.co.kr/hwpml/2011/head", "hh"),
    ("http://www.hancom.co.kr/hwpml/2011/history", "hhs"),
    ("http://www.hancom.co.kr/hwpml/2011/master-page", "hm"),
];

/// A prefix of the file and its usual name. The prefix is empty for the names without one.
struct Renamed {
    prefix: String,
    usual: &'static str,
    /// The first element also declares the usual prefix. A second declaration is an error.
    has_usual: bool,
}

/// The prefix of a declaration: empty for `xmlns`, `ns0` for `xmlns:ns0`.
fn declared_prefix(name: &str) -> Option<&str> {
    match name.strip_prefix("xmlns")? {
        "" => Some(""),
        rest => rest.strip_prefix(':'),
    }
}

fn renamed(first: &BytesStart) -> Option<Vec<Renamed>> {
    let mut declared = Vec::new();
    for attribute in first.attributes() {
        let attribute = attribute.ok()?;
        if let Some(prefix) = declared_prefix(attribute.key.as_ref()) {
            declared.push((prefix.to_string(), attribute.value.to_string()));
        }
    }
    let mut renamed = Vec::new();
    for (prefix, name) in &declared {
        let Some((_, usual)) = USUAL.iter().find(|(usual, _)| usual == name) else {
            continue;
        };
        if prefix == usual {
            continue;
        }
        let other = declared.iter().find(|(prefix, _)| prefix == usual);
        // The usual prefix has another meaning in this file.
        if other.is_some_and(|(_, other)| other != name) {
            return None;
        }
        renamed.push(Renamed {
            prefix: prefix.clone(),
            usual,
            has_usual: other.is_some(),
        });
    }
    (!renamed.is_empty()).then_some(renamed)
}

/// The names in a tag: that of the element first, then those of its attributes.
fn names(tag: &str) -> Vec<Range<usize>> {
    let bytes = tag.as_bytes();
    let ends_name = |byte: u8| byte.is_ascii_whitespace() || matches!(byte, b'=' | b'/' | b'>');
    let mut names = Vec::new();
    let mut at = 1 + usize::from(bytes.get(1) == Some(&b'/'));
    while at < bytes.len() {
        match bytes[at] {
            quote @ (b'"' | b'\'') => {
                let rest = &bytes[at + 1..];
                at += 2 + rest
                    .iter()
                    .position(|byte| *byte == quote)
                    .unwrap_or(rest.len());
            }
            byte if ends_name(byte) => at += 1,
            _ => {
                let rest = &bytes[at..];
                let length = rest
                    .iter()
                    .position(|byte| ends_name(*byte))
                    .unwrap_or(rest.len());
                names.push(at..at + length);
                at += length;
            }
        }
    }
    names
}

fn usual_name(name: &str, is_element: bool, renamed: &[Renamed]) -> Option<String> {
    let find = |prefix: &str| renamed.iter().find(|renamed| renamed.prefix == prefix);
    if !is_element {
        if let Some(prefix) = declared_prefix(name) {
            return find(prefix)
                .filter(|renamed| !renamed.has_usual)
                .map(|renamed| format!("xmlns:{}", renamed.usual));
        }
    }
    match name.split_once(':') {
        Some((prefix, local)) => find(prefix).map(|renamed| format!("{}:{local}", renamed.usual)),
        // An attribute without a prefix belongs to its element.
        None if is_element => find("").map(|renamed| format!("{}:{name}", renamed.usual)),
        None => None,
    }
}

fn rename(xml: &str) -> Option<String> {
    let mut reader = Reader::from_str(xml);
    let renamed = loop {
        match reader.read_event().ok()? {
            Event::Start(first) | Event::Empty(first) => break renamed(&first)?,
            Event::Eof => return None,
            _ => {}
        }
    };
    let mut out = String::with_capacity(xml.len());
    let mut copied = 0;
    let mut reader = Reader::from_str(xml);
    loop {
        let start = reader.buffer_position() as usize;
        match reader.read_event().ok()? {
            Event::Start(_) | Event::Empty(_) | Event::End(_) => {
                let tag = &xml[start..reader.buffer_position() as usize];
                for (index, name) in names(tag).into_iter().enumerate() {
                    if let Some(usual) = usual_name(&tag[name.clone()], index == 0, &renamed) {
                        out.push_str(&xml[copied..start + name.start]);
                        out.push_str(&usual);
                        copied = start + name.end;
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    out.push_str(&xml[copied..]);
    Some(out)
}

/// The same XML with the usual prefixes. A file that has them, or that is not correct XML, stays as it is.
pub(super) fn with_usual_prefixes(xml: String) -> String {
    rename(&xml).unwrap_or(xml)
}
