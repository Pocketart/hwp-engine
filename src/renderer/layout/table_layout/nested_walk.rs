//! What the height of a fragment needs to know about the tables inside a cell.
//!
//! `mixed_nested_flow_extra_for_height` goes through the units of a cell in groups, and only the groups of the
//! fragment add height. The places of the groups do not depend on the fragment, and a group with a unit of the
//! fragment on each side of it always adds the same height. Both are kept for each list of units. A cell over many
//! pages is then read one time, not one time for each page.

use super::row_physical_band::CutHeight;
use super::{CellUnit, LayoutEngine, ResolvedStyleSet};
use crate::model::control::Control;
use crate::model::table::{Cell, Table};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// A shorter list is read from its start.
const MIN_UNITS: usize = 64;

pub(super) struct Places {
    /// The list stays alive, so another list cannot get its address.
    units: Arc<Vec<CellUnit>>,
    /// The groups in rising order. None: a paragraph has two groups, so read the full list.
    groups: Option<Vec<Group>>,
    /// The height of the header that each table repeats, by its first unit. Tables without one are not here.
    headers: OnceLock<Vec<(usize, f64)>>,
}

/// A group of a nested table goes up to the next nested table, so it can have many more units than its table.
pub(super) struct Group {
    pub(super) start: usize,
    /// Its last unit that can add height.
    pub(super) last: usize,
    /// The next mixed unit of another paragraph. The walk continues there after it read the mixed units.
    pub(super) next: usize,
    /// What it adds to a fragment that has units before and after it, for each `CutHeight`.
    inside: [OnceLock<NestedExtra>; 2],
}

/// What nested tables add to the height of a fragment.
#[derive(Clone, Copy, Default)]
pub(super) struct NestedExtra {
    pub(super) height: f64,
    /// What the cell needs around its text. It is the largest value of all tables, not their sum.
    pub(super) parent_padding: f64,
}

/// By the address of the list of units.
#[derive(Default)]
pub(crate) struct NestedWalks(std::cell::RefCell<HashMap<usize, Arc<Places>>>);

impl NestedWalks {
    pub(crate) fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

impl Places {
    pub(super) fn groups(&self) -> Option<&[Group]> {
        self.groups.as_deref()
    }
}

impl Group {
    /// The height that does not depend on the fragment `lo..hi`. None: the fragment divides the group or ends at it.
    pub(super) fn inside(
        &self,
        lo: usize,
        hi: usize,
        purpose: CutHeight,
    ) -> Option<&OnceLock<NestedExtra>> {
        (lo <= self.start && self.last + 1 < hi).then(|| &self.inside[purpose as usize])
    }
}

impl LayoutEngine {
    /// None: the list is short, or it belongs to a temporary copy of a cell. `visited` counts the units that this
    /// function reads.
    pub(super) fn nested_places(
        &self,
        cell: &Cell,
        units: &Arc<Vec<CellUnit>>,
        visited: &mut u64,
    ) -> Option<Arc<Places>> {
        if units.len() < MIN_UNITS {
            return None;
        }
        let address = Arc::as_ptr(units) as usize;
        let known = self.nested_walks.0.borrow().get(&address).cloned();
        if let Some(places) = known.filter(|places| Arc::ptr_eq(&places.units, units)) {
            return Some(places);
        }
        // A temporary copy of a cell has a new list for each question.
        let place = std::ptr::from_ref(cell) as usize;
        let stays = (self.cell_units_cache.borrow().get(&place))
            .is_some_and(|kept| Arc::ptr_eq(kept, units));
        if !stays {
            return None;
        }
        *visited += units.len() as u64;
        let places = Arc::new(Places {
            units: Arc::clone(units),
            groups: self.groups(cell, units),
            headers: OnceLock::new(),
        });
        (self.nested_walks.0.borrow_mut()).insert(address, Arc::clone(&places));
        Some(places)
    }

    /// The height of the headers that the tables in `start..end` repeat.
    pub(super) fn repeated_header_heights(
        &self,
        cell: &Cell,
        table: &Table,
        styles: &ResolvedStyleSet,
        start: usize,
        end: usize,
    ) -> f64 {
        let units = self.cell_units(cell, table, styles);
        let (start, end) = (start.min(units.len()), end.min(units.len()));
        let places = self.nested_places(cell, &units, &mut 0);
        let Some(places) = places.filter(|places| places.groups.is_some()) else {
            return self.header_heights(cell, &units, styles, start..end, |_, _| ());
        };
        let headers = places.headers.get_or_init(|| {
            let mut headers = Vec::new();
            let all = 0..units.len();
            self.header_heights(cell, &units, styles, all, |unit, height| {
                headers.push((unit, height));
            });
            headers
        });
        // Only the table at the start can begin in the middle.
        let first = units[start..end].first().map_or(0, |first| {
            let same = |unit: &&CellUnit| unit.para_idx == first.para_idx;
            units[start..end].iter().take_while(same).count()
        });
        let height = self.header_heights(cell, &units, styles, start..start + first, |_, _| ());
        let from = headers.partition_point(|(unit, _)| *unit < start + first);
        (headers[from..].iter())
            .take_while(|(unit, _)| *unit < end)
            .fold(height, |sum, (_, height)| sum + height)
    }

    /// Follows the steps of `add_nested_group_extra` without adding heights.
    fn groups(&self, cell: &Cell, units: &[CellUnit]) -> Option<Vec<Group>> {
        let mut groups = Vec::new();
        let mixed: Vec<usize> = (units.iter().enumerate())
            .filter_map(|(at, unit)| unit.mixed_nested_fragment.then_some(at))
            .collect();
        let mut paragraphs = std::collections::HashSet::new();
        let mut at = 0;
        while at < units.len() {
            let first = &units[at];
            let para = cell.paragraphs.get(first.para_idx);
            let own_frame = para.is_some_and(crate::renderer::para_has_no_stored_line_segs)
                || first.nested_row_flow_edges.is_some();
            if own_frame && (first.mixed_nested_fragment || first.nested_row.is_some()) {
                let run = units[at..]
                    .iter()
                    .take_while(|unit| unit.para_idx == first.para_idx)
                    .count();
                let hosts_table = para.is_some_and(|para| {
                    (para.controls.iter()).any(|control| matches!(control, Control::Table(_)))
                });
                if hosts_table
                    || units[at..at + run]
                        .iter()
                        .all(|unit| unit.nested_row.is_some())
                {
                    if !paragraphs.insert(first.para_idx) {
                        return None;
                    }
                    groups.push(Group {
                        start: at,
                        last: at + run - 1,
                        next: (mixed.get(mixed.partition_point(|mixed| *mixed < at + run)))
                            .map_or(units.len(), |next| *next),
                        inside: Default::default(),
                    });
                    at += run;
                    continue;
                }
            }
            if !first.mixed_nested_fragment || para.is_none() {
                // It adds no height, and a walk can start behind it.
                at += 1;
                continue;
            }
            if !paragraphs.insert(first.para_idx) {
                return None;
            }
            let start = at;
            let mut last = at;
            while at < units.len() {
                if units[at].mixed_nested_fragment {
                    if units[at].para_idx != first.para_idx {
                        break;
                    }
                    last = at;
                }
                at += 1;
            }
            groups.push(Group {
                start,
                last,
                next: at,
                inside: Default::default(),
            });
        }
        Some(groups)
    }
}
