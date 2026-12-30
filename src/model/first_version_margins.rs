//! The mark for a document that the first version of the program saved as HWPX.
//!
//! Its lines have other paragraph margins than its header, and the layout corrects them. A later save keeps the lines,
//! so it must keep the mark too. In the model, the mark is the old value of [`HWP5_ORIGIN_HWPX_MARKER_PATH`].

use super::document::{Document, HWP5_ORIGIN_HWPX_MARKER_PATH, HWP5_ORIGIN_HWPX_PARAGRAPH_AXIS};

const FIRST_VERSION: &[u8] = b"1";
const SCHEMA: &str = "1.2";

/// The mark in an HWPX file. Its lines have new positions, so the value of the other mark must be new.
pub const HWPX_PART: &str = "META-INF/rhwp-first-version-margins";
/// The part of an HWPX file whose `xmlVersion` gives the unit of the margins.
const VERSION_PART: &str = "version.xml";

/// The mark in an HWP file. It contains the `version.xml` of the HWPX file, for a later save as HWPX.
pub const HWP_STREAM: &str = "/RhwpFirstVersionMargins";

fn marker(parts: &mut [(String, Vec<u8>)]) -> Option<&mut Vec<u8>> {
    let mut parts = parts.iter_mut();
    let found = parts.find(|(path, _)| path == HWP5_ORIGIN_HWPX_MARKER_PATH);
    found.map(|(_, value)| value)
}

/// True if the lines of the document have the margins of the first version.
pub fn applies(doc: &Document) -> bool {
    doc.hwpx_aux_entry(HWP5_ORIGIN_HWPX_MARKER_PATH) == Some(FIRST_VERSION)
        && doc.doc_info.hwpml_version.as_deref() == Some(SCHEMA)
}

/// The content of [`HWP_STREAM`]. `None`: the document needs no mark.
pub fn hwp_stream(doc: &Document) -> Option<Vec<u8>> {
    applies(doc).then(|| {
        doc.hwpx_aux_entry(VERSION_PART)
            .unwrap_or_default()
            .to_vec()
    })
}

/// Gives the HWPX copy of a document the mark of the new version, and the mark for the margins if they apply.
pub fn mark_hwpx(doc: &mut Document) {
    let first = applies(doc);
    if let Some(value) = marker(&mut doc.hwpx_aux_entries) {
        *value = HWP5_ORIGIN_HWPX_PARAGRAPH_AXIS.to_vec();
        if first {
            doc.hwpx_aux_entries
                .push((HWPX_PART.to_string(), b"1".to_vec()));
        }
    }
}

/// Puts the mark of an HWPX file back into the model. The caller has read the positions of the lines.
pub fn restore_from_hwpx(parts: &mut [(String, Vec<u8>)]) {
    if let Some(value) = marker(parts) {
        *value = FIRST_VERSION.to_vec();
    }
}

/// Puts the mark of an HWP file back into the model.
pub fn restore_from_hwp(doc: &mut Document) {
    let Some(at) = doc
        .extra_streams
        .iter()
        .position(|(path, _)| path == HWP_STREAM)
    else {
        return;
    };
    let (_, version) = doc.extra_streams.remove(at);
    if !version.is_empty() {
        doc.hwpx_aux_entries
            .push((VERSION_PART.to_string(), version));
    }
    doc.hwpx_aux_entries.push((
        HWP5_ORIGIN_HWPX_MARKER_PATH.to_string(),
        FIRST_VERSION.to_vec(),
    ));
    doc.doc_info.hwpml_version = Some(SCHEMA.to_string());
}
