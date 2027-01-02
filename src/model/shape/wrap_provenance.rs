//! HWPX has two kinds of wrap that HWP cannot hold: `TIGHT` and `THROUGH`. Hancom's program writes
//! them to HWP as "square", and this engine does the same. This private stream keeps the first value,
//! so the pages stay the same when this engine opens the saved file.
//!
//! The stream names each object by its place in the section. The digest of the section protects the
//! names: if another program changed the section, its own values are used.

use super::TextWrap;
use crate::model::document::Section;
use crate::model::walk::{exclusive, shared};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const STREAM: &str = "/RhwpObjectWrap";
pub(crate) const MAX_BYTES: usize = 4 * 1024 * 1024;

/// The number of the section stream, and the digest of its bytes.
type SectionKey = (usize, [u8; 32]);

/// The objects of one section that have a wrap which HWP cannot hold.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
struct Wraps {
    /// The number of all objects of the section, as a second check of the places.
    objects: usize,
    tight: Vec<usize>,
    through: Vec<usize>,
}

/// The kept values of all sections of a file.
#[derive(Default)]
pub(crate) struct Sections(BTreeMap<SectionKey, Wraps>);

#[derive(Deserialize, Serialize)]
struct Envelope {
    version: u8,
    sections: Vec<(SectionKey, Wraps)>,
}

impl Sections {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn decode(bytes: &[u8]) -> Self {
        if bytes.len() > MAX_BYTES {
            return Self::default();
        }
        match serde_json::from_slice::<Envelope>(bytes) {
            Ok(Envelope {
                version: 1,
                sections,
            }) => Self(sections.into_iter().collect()),
            _ => Self::default(),
        }
    }

    /// `None` says that the file needs no stream.
    pub(crate) fn encode(self) -> Result<Option<Vec<u8>>, String> {
        if self.is_empty() {
            return Ok(None);
        }
        let envelope = Envelope {
            version: 1,
            sections: self.0.into_iter().collect(),
        };
        let bytes = serde_json::to_vec(&envelope).map_err(|error| error.to_string())?;
        // The document is complete without this stream.
        Ok((bytes.len() <= MAX_BYTES).then_some(bytes))
    }

    /// Call this with the bytes that the file gets for this section.
    pub(crate) fn keep(&mut self, section: &Section, stream: usize, digest: [u8; 32]) {
        let mut wraps = Wraps::default();
        shared::paragraphs(&section.paragraphs, &mut |part| {
            let shared::Part::Object(common) = part else {
                return;
            };
            match common.text_wrap {
                TextWrap::Tight => wraps.tight.push(wraps.objects),
                TextWrap::Through => wraps.through.push(wraps.objects),
                _ => {}
            }
            wraps.objects += 1;
        });
        if !wraps.tight.is_empty() || !wraps.through.is_empty() {
            self.0.insert((stream, digest), wraps);
        }
    }

    /// Gives the objects of a file their first wrap. Call this directly after the sections are read.
    pub(crate) fn restore(&self, sections: &mut [Section]) {
        if self.is_empty() {
            return;
        }
        for (stream, section) in sections.iter_mut().enumerate() {
            // The bytes of a section with a history of changes are not the bytes of its text.
            if section.raw_provenance.is_some() {
                continue;
            }
            let Some(bytes) = &section.raw_stream else {
                continue;
            };
            let digest = crate::model::line_seg_tags::section_digest(bytes);
            if let Some(wraps) = self.0.get(&(stream, digest)) {
                wraps.restore(section);
            }
        }
    }
}

impl Wraps {
    fn restore(&self, section: &mut Section) {
        let mut objects = 0;
        shared::paragraphs(&section.paragraphs, &mut |part| {
            objects += usize::from(matches!(part, shared::Part::Object(_)));
        });
        if objects != self.objects {
            return;
        }
        let mut place = 0;
        exclusive::paragraphs(&mut section.paragraphs, &mut |part| {
            let exclusive::Part::Object(common) = part else {
                return;
            };
            if common.text_wrap == TextWrap::Square {
                if self.tight.binary_search(&place).is_ok() {
                    common.text_wrap = TextWrap::Tight;
                } else if self.through.binary_search(&place).is_ok() {
                    common.text_wrap = TextWrap::Through;
                }
            }
            place += 1;
        });
    }
}
