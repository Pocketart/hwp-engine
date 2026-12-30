//! The resolved styles that edits use before the next page layout.
//!
//! To resolve the styles, the engine reads all style tables and, for some documents, the text
//! of all tables. A command for many paragraphs needs this only once.

use super::DocumentCore;
use crate::renderer::style_resolver::ResolvedStyleSet;
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct EditStyles {
    /// A command runs that uses the same styles for all of its paragraphs.
    once: bool,
    /// The styles that this command resolved for its first paragraph.
    held: Option<Arc<ResolvedStyleSet>>,
}

impl DocumentCore {
    /// The styles for a new line layout of a paragraph.
    pub(crate) fn edit_styles(&mut self) -> Arc<ResolvedStyleSet> {
        if let Some(held) = &self.edit_styles.held {
            return Arc::clone(held);
        }
        let styles = Arc::new(self.resolve_render_styles());
        if self.edit_styles.once {
            self.edit_styles.held = Some(Arc::clone(&styles));
        }
        styles
    }

    /// Runs `edit` for many paragraphs with styles that the engine resolves once.
    ///
    /// `edit` must not change a style, a font or the text of a paragraph. It only finds the
    /// lines and their positions again.
    pub(crate) fn with_styles_resolved_once<T>(&mut self, edit: impl FnOnce(&mut Self) -> T) -> T {
        if self.edit_styles.once {
            return edit(self);
        }
        self.edit_styles.once = true;
        self.edit_styles.held = None;
        let result = edit(self);
        self.edit_styles.once = false;
        self.edit_styles.held = None;
        result
    }
}
