//! Reads the pages that show a table or a shape.

use super::super::DocumentCore;
use crate::error::HwpError;

/// How much of a control a caller needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pages {
    First,
    All,
}

impl DocumentCore {
    /// Reads the pages of one control: the first page from `start` that has it, and the pages
    /// after it that also have it. If no page from `start` has it, the last page before `start`
    /// is the answer. `read` gives `None` for a page without the control. With `Pages::First`,
    /// the answer has only the first of these pages.
    pub(crate) fn read_pages_of_control<T>(
        &self,
        _section: usize,
        _para: usize,
        path: &[(usize, usize, usize)],
        start: u32,
        wanted: Pages,
        read: impl FnMut(&Self, u32) -> Result<Option<T>, HwpError>,
    ) -> Result<Vec<T>, HwpError> {
        if path.is_empty() {
            return Ok(Vec::new());
        }
        self.read_all_pages_from(self.page_count(), start, wanted, read)
    }

    fn read_all_pages_from<T>(
        &self,
        count: u32,
        start: u32,
        wanted: Pages,
        mut read: impl FnMut(&Self, u32) -> Result<Option<T>, HwpError>,
    ) -> Result<Vec<T>, HwpError> {
        let mut found = Vec::new();
        for page in start..count {
            match read(self, page)? {
                Some(here) if wanted == Pages::First => return Ok(vec![here]),
                Some(here) => found.push(here),
                None if !found.is_empty() => return Ok(found),
                None => {}
            }
        }
        if found.is_empty() {
            for page in (0..start.min(count)).rev() {
                if let Some(here) = read(self, page)? {
                    found.push(here);
                    break;
                }
            }
        }
        Ok(found)
    }
}
