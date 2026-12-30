//! What each section receives from the sections before it: the last page number, the place of the
//! page number, headers, footers and master pages.
//!
//! The lines and the page breaks of a section do not depend on these values. If a section has no
//! edit and receives other values, its pages get new numbers, margins and headers from the state
//! that they had before this step. The section is not measured or divided again.
use crate::model::control::PageNumberPos;
use crate::renderer::page_layout::PageLayoutInfo;
use crate::renderer::pagination::{HeaderFooterRef, MasterPageRef, PaginationResult};
use crate::storage::{try_clone, Storage};

/// The first value of a pair is for odd pages, the second for even pages.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Received {
    pub page_number_pos: Option<PageNumberPos>,
    pub last_page_number: u32,
    pub headers: (Option<HeaderFooterRef>, Option<HeaderFooterRef>),
    pub footers: (Option<HeaderFooterRef>, Option<HeaderFooterRef>),
    pub master_pages: (Option<MasterPageRef>, Option<MasterPageRef>),
}

/// A page before the values of other sections change it.
struct OwnPage {
    page_number: u32,
    page_number_pos: Option<PageNumberPos>,
    header: Option<HeaderFooterRef>,
    footer: Option<HeaderFooterRef>,
    layout: PageLayoutInfo,
    zones: Vec<Option<PageLayoutInfo>>,
}

struct SectionPages {
    received: Received,
    pages: Vec<OwnPage>,
}

/// The first section receives nothing and has no entry.
#[derive(Default)]
pub(crate) struct SectionCarries(Vec<Option<SectionPages>>);

impl SectionCarries {
    /// The section has pages for other values than these.
    pub(crate) fn changed(&self, section: usize, received: &Received) -> bool {
        section > 0
            && self
                .0
                .get(section)
                .and_then(Option::as_ref)
                .is_none_or(|kept| kept.received != *received)
    }

    /// Puts the pages back to their state before the values of other sections. Returns false if
    /// the pages are not the ones that were kept.
    pub(crate) fn restore<S: Storage>(
        &self,
        section: usize,
        result: &mut PaginationResult,
        storage: &S,
    ) -> Result<bool, S::Error> {
        let Some(kept) = self.0.get(section).and_then(Option::as_ref) else {
            return Ok(false);
        };
        let same = kept.pages.len() == result.pages.len()
            && kept
                .pages
                .iter()
                .zip(&result.pages)
                .all(|(own, page)| own.zones.len() == page.column_contents.len());
        if !same {
            return Ok(false);
        }
        for (own, page) in kept.pages.iter().zip(&mut result.pages) {
            page.page_number = own.page_number;
            page.page_number_pos = try_clone(&own.page_number_pos, storage)?;
            page.active_header = try_clone(&own.header, storage)?;
            page.active_footer = try_clone(&own.footer, storage)?;
            page.layout = try_clone(&own.layout, storage)?;
            for (zone, column) in own.zones.iter().zip(&mut page.column_contents) {
                column.zone_layout = try_clone(zone, storage)?;
            }
        }
        Ok(true)
    }

    /// Call this before the received values change the pages.
    pub(crate) fn keep<S: Storage>(
        &mut self,
        section: usize,
        received: Received,
        result: &PaginationResult,
        storage: &S,
    ) -> Result<(), S::Error> {
        if section == 0 {
            return Ok(());
        }
        let mut pages = storage.vec(result.pages.len())?;
        for page in &result.pages {
            let mut zones = storage.vec(page.column_contents.len())?;
            for column in &page.column_contents {
                zones.push(try_clone(&column.zone_layout, storage)?);
            }
            pages.push(OwnPage {
                page_number: page.page_number,
                page_number_pos: try_clone(&page.page_number_pos, storage)?,
                header: try_clone(&page.active_header, storage)?,
                footer: try_clone(&page.active_footer, storage)?,
                layout: try_clone(&page.layout, storage)?,
                zones,
            });
        }
        while self.0.len() <= section {
            storage.push(&mut self.0, None)?;
        }
        self.0[section] = Some(SectionPages { received, pages });
        Ok(())
    }
}
