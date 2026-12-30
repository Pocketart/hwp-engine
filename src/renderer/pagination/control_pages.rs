//! The pages of each paragraph, table and shape of one section.
//!
//! The pagination knows on which page each item is. This record turns that into an answer for
//! one table without a look at all pages. It belongs to one pagination result, and the first
//! question fills it. New pages come with a new result, thus with an empty record.

use super::{PageContent, PageItem};
use crate::model::table::Table;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Default)]
pub struct ControlPages(OnceLock<Record>);

impl ControlPages {
    pub(crate) fn of(&self, pages: &[PageContent]) -> &Record {
        let record = self.0.get_or_init(|| Record::of(pages));
        debug_assert_eq!(record.pages, pages.len());
        record
    }

    /// Call this when pages of a result go away.
    pub(crate) fn forget(&mut self) {
        self.0 = OnceLock::new();
    }
}

/// Where the pagination keeps an item. The page counts from the start of the section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ItemPlace {
    pub(crate) page: u32,
    column: u32,
    item: u32,
}

impl ItemPlace {
    pub(crate) fn item<'p>(&self, pages: &'p [PageContent]) -> &'p PageItem {
        &pages[self.page as usize].column_contents[self.column as usize].items[self.item as usize]
    }
}

/// Each list is in the order of its numbers, and then in the order of the pages.
#[derive(Debug)]
pub(crate) struct Record {
    pages: usize,
    paragraphs: Vec<(usize, u32)>,
    /// The paragraph of a table, and a page with paragraphs beside this table.
    beside_tables: Vec<(usize, u32)>,
    controls: Vec<((usize, usize), ItemPlace)>,
    /// A table over the text has an item only on its first page. These pages draw its rest.
    rests: Vec<((usize, usize), u32)>,
    /// The number of cells at the time of the check, and its result.
    in_order: Mutex<HashMap<(usize, usize), (usize, bool)>>,
}

impl Record {
    fn of(pages: &[PageContent]) -> Self {
        let mut paragraphs = Vec::new();
        let mut beside_tables = Vec::new();
        let mut controls = Vec::new();
        let mut rests = Vec::new();
        for (page, content) in pages.iter().enumerate() {
            let page = page as u32;
            for (column, content) in content.column_contents.iter().enumerate() {
                for (item, content) in content.items.iter().enumerate() {
                    let (para, control) = match content {
                        PageItem::FullParagraph { para_index }
                        | PageItem::PartialParagraph { para_index, .. } => (*para_index, None),
                        PageItem::Table {
                            para_index,
                            control_index,
                        }
                        | PageItem::PartialTable {
                            para_index,
                            control_index,
                            ..
                        }
                        | PageItem::Shape {
                            para_index,
                            control_index,
                            ..
                        } => (*para_index, Some(*control_index)),
                        PageItem::EndnoteSeparator { .. } => continue,
                    };
                    paragraphs.push((para, page));
                    if let Some(control) = control {
                        let place = ItemPlace {
                            page,
                            column: column as u32,
                            item: item as u32,
                        };
                        controls.push(((para, control), place));
                    }
                }
                for rest in &content.overlay_continuations {
                    rests.push(((rest.para_index, rest.control_index), page));
                }
                for beside in &content.wrap_around_paras {
                    paragraphs.push((beside.para_index, page));
                    paragraphs.push((beside.table_para_index, page));
                    beside_tables.push((beside.table_para_index, page));
                }
            }
        }
        paragraphs.sort_unstable();
        paragraphs.dedup();
        beside_tables.sort_unstable();
        beside_tables.dedup();
        rests.sort_unstable();
        // A stable sort: the items of one control stay in the order of the pages.
        controls.sort_by_key(|(control, _)| *control);
        Self {
            pages: pages.len(),
            paragraphs,
            beside_tables,
            controls,
            rests,
            in_order: Mutex::default(),
        }
    }

    pub(crate) fn of_paragraph(&self, para: usize) -> impl Iterator<Item = u32> + '_ {
        run(&self.paragraphs, para).iter().map(|(_, page)| *page)
    }

    pub(crate) fn beside_table(&self, para: usize) -> impl Iterator<Item = u32> + '_ {
        run(&self.beside_tables, para).iter().map(|(_, page)| *page)
    }

    pub(crate) fn of_control(&self, para: usize, control: usize) -> &[((usize, usize), ItemPlace)] {
        run(&self.controls, (para, control))
    }

    /// The pages that draw the rest of a table without an item for it.
    pub(crate) fn rests_of(&self, para: usize, control: usize) -> impl Iterator<Item = u32> + '_ {
        run(&self.rests, (para, control))
            .iter()
            .map(|(_, page)| *page)
    }

    /// The answer of `check` for this table. An edit can change the cells before the next
    /// pagination, so the answer is only for this number of cells.
    pub(crate) fn in_order(
        &self,
        para: usize,
        control: usize,
        table: &Table,
        check: impl FnOnce() -> bool,
    ) -> bool {
        let mut known = self.in_order.lock().unwrap_or_else(|e| e.into_inner());
        let entry = known
            .entry((para, control))
            .and_modify(|(cells, _)| {
                if *cells != table.cells.len() {
                    *cells = usize::MAX;
                }
            })
            .or_insert((usize::MAX, false));
        if entry.0 == usize::MAX {
            *entry = (table.cells.len(), check());
        }
        entry.1
    }
}

fn run<K: Ord + Copy, V>(list: &[(K, V)], key: K) -> &[(K, V)] {
    let start = list.partition_point(|(known, _)| *known < key);
    let length = list[start..].partition_point(|(known, _)| *known == key);
    &list[start..start + length]
}
