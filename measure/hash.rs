//! Hashes of documents for the tools that compare two builds.

// Each tool uses only a part of these hashes.
#![allow(dead_code)]

use rhwp::DocumentCore;

/// FNV-1a with 64 bits. It is the same in each build and needs no library.
pub struct Hash(pub u64);

/// A hash of the debug text of a value. The properties of a form have no fixed order in this text.
struct DebugHash {
    hash: Hash,
    has_form: bool,
}

impl Hash {
    pub fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    pub fn of(bytes: &[u8]) -> u64 {
        let mut hash = Self::new();
        hash.add(bytes);
        hash.0
    }

    pub fn add(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

impl std::fmt::Write for DebugHash {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        self.hash.add(text.as_bytes());
        self.has_form |= text == "FormObject";
        Ok(())
    }
}

/// `json` has fewer fields, but its order is fixed.
fn debug_hash(value: &impl std::fmt::Debug, json: impl Fn() -> Vec<u8>) -> u64 {
    let mut out = DebugHash {
        hash: Hash::new(),
        has_form: false,
    };
    std::fmt::write(&mut out, format_args!("{value:?}")).unwrap();
    if out.has_form {
        Hash::of(&json())
    } else {
        out.hash.0
    }
}

/// All paragraphs with their saved lines.
pub fn sections(doc: &DocumentCore) -> u64 {
    let sections = &doc.document().sections;
    debug_hash(sections, || {
        let sections: Vec<_> = sections
            .iter()
            .map(|section| (&section.section_def, &section.paragraphs))
            .collect();
        serde_json::to_vec(&sections).unwrap()
    })
}

pub fn styles(doc: &DocumentCore) -> u64 {
    let info = &doc.document().doc_info;
    debug_hash(
        &(
            &info.char_shapes,
            &info.para_shapes,
            &info.styles,
            &info.border_fills,
            &info.font_faces,
            &info.numberings,
            &info.bullets,
            &info.tab_defs,
        ),
        Vec::new,
    )
}

/// The paragraphs without the marks of their section, and if each section still uses the rules for its saved layout.
pub fn paragraphs(doc: &DocumentCore) -> String {
    let sections = &doc.document().sections;
    let mut out = Hash::new();
    let mut kept = String::new();
    for section in sections {
        let hash = debug_hash(&section.paragraphs, || {
            serde_json::to_vec(&section.paragraphs).unwrap()
        });
        out.add(&hash.to_le_bytes());
        kept.push(if section.layout_edited() { '-' } else { '+' });
    }
    format!("{:016x} {kept}", out.0)
}
