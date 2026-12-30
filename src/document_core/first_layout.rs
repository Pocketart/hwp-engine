//! Opens a document without its first page layout, so that this layout can use the widths of the browser.
//!
//! The usual order in the editor is: open, set the font environment, collect and register the widths, then
//! `finish_opening`. The document has no pages before `finish_opening`. Do not edit or save it before that call.

use super::DocumentCore;
use crate::error::HwpError;
use crate::parser::FileFormat;

/// What to do with the page layout when a document is opened.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FirstLayout {
    /// The layout of all pages is part of the opening.
    Full,
    /// Pages come one after the other, as the viewer asks for them.
    Viewport,
    /// `finish_opening` does the layout.
    Waits,
}

impl DocumentCore {
    /// Like `from_bytes`, but the page layout waits for `finish_opening`.
    ///
    /// Some documents are ready at once, because their opening has more steps after the layout. These are PDF files
    /// and documents for distribution.
    pub fn from_bytes_before_layout(data: &[u8]) -> Result<DocumentCore, HwpError> {
        let format = crate::parser::detect_format(data);
        if !matches!(
            format,
            FileFormat::Hwp | FileFormat::Hwpx | FileFormat::Hwp3 | FileFormat::Hml
        ) {
            return Self::from_bytes(data);
        }
        let parsed = crate::parser::parse_document_for_core(data, None, false)
            .map_err(|error| HwpError::InvalidFile(error.to_string()))?;
        let first = match parsed.document.header.distribution {
            true => FirstLayout::Full,
            false => FirstLayout::Waits,
        };
        Self::initialize_parsed_document(parsed, format, first, &crate::storage::Unbounded)
    }

    /// Gives the first layout the same input as each later one. Without this step, a new layout without an edit can move
    /// text to a different line or page.
    pub(crate) fn prepare_first_layout<S: crate::storage::Storage>(
        &mut self,
        storage: &S,
    ) -> Result<(), S::Error> {
        self.document.seal_body_controls();
        crate::renderer::style_resolver::use_declared_source_programs(
            &self.document,
            &mut self.styles,
            storage,
        )
    }

    /// True: the document has no pages yet.
    pub fn first_layout_waits(&self) -> bool {
        self.first_layout_waits
    }

    /// Does the first page layout with the fonts and the widths that are set now. False: there was no layout to do.
    pub fn finish_opening(&mut self) -> bool {
        if !std::mem::take(&mut self.first_layout_waits) {
            return false;
        }
        self.rebuild_derived_state();
        // The same last steps as in `initialize_parsed_document`.
        self.document.seal_body_raw_provenance();
        self.capture_loaded_source_frames();
        true
    }
}
