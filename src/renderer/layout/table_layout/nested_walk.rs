//! Where the walk over the tables inside a cell can start for one fragment.
//!
//! `mixed_nested_flow_extra_for_height` goes through the units of a cell in groups, and only the groups of the
//! fragment add height. The groups before the fragment do not depend on it, so their places are kept for each list of
//! units. A cell over many pages is then read one time, not one time for each page.

use super::{CellUnit, LayoutEngine};
use crate::model::control::Control;
use crate::model::table::Cell;
use std::collections::HashMap;
use std::sync::Arc;

/// A shorter list is read from its start.
const MIN_UNITS: usize = 64;

struct Places {
    /// The list stays alive, so another list cannot get its address.
    units: Arc<Vec<CellUnit>>,
    /// The groups in rising order. None: a paragraph has two groups, so read the full list.
    groups: Option<Arc<[Group]>>,
}

/// A group of a nested table goes up to the next nested table, so it can have many more units than its table.
#[derive(Clone, Copy)]
struct Group {
    start: usize,
    /// Its last unit that can add height.
    last: usize,
    /// The next mixed unit of another paragraph. The walk continues there after it read the mixed units.
    next: usize,
}

/// By the address of the list of units.
#[derive(Default)]
pub(crate) struct NestedWalks(std::cell::RefCell<HashMap<usize, Places>>);

impl NestedWalks {
    pub(crate) fn clear(&self) {
        self.0.borrow_mut().clear();
    }
}

/// The units that the walk must read.
pub(super) struct WalkRange {
    pub start: usize,
    pub end: usize,
    groups: Option<Arc<[Group]>>,
}

impl WalkRange {
    /// For the mixed units of the paragraph at `unit`: the end of the units to read, and where the walk continues.
    /// None: read up to the next mixed unit of another paragraph and continue there.
    pub(super) fn mixed_run(&self, unit: usize) -> Option<(usize, usize)> {
        let groups = self.groups.as_ref()?;
        let place = groups.partition_point(|group| group.start <= unit);
        let group = groups[..place].last().filter(|group| unit <= group.last)?;
        Some((group.last + 1, group.next))
    }
}

impl LayoutEngine {
    /// The groups that touch `lo..hi`. `visited` counts the units that this function reads.
    pub(super) fn nested_walk_range(
        &self,
        cell: &Cell,
        units: &Arc<Vec<CellUnit>>,
        lo: usize,
        hi: usize,
        visited: &mut u64,
    ) -> WalkRange {
        let all = WalkRange {
            start: 0,
            end: units.len(),
            groups: None,
        };
        if units.len() < MIN_UNITS {
            return all;
        }
        let address = Arc::as_ptr(units) as usize;
        let known = (self.nested_walks.0.borrow())
            .get(&address)
            .filter(|places| Arc::ptr_eq(&places.units, units))
            .map(|places| places.groups.clone());
        let groups = known.unwrap_or_else(|| {
            *visited += units.len() as u64;
            let groups: Option<Arc<[Group]>> = self.groups(cell, units).map(Into::into);
            // A temporary copy of a cell has a new list for each question.
            let place = std::ptr::from_ref(cell) as usize;
            let stays = (self.cell_units_cache.borrow().get(&place))
                .is_some_and(|kept| Arc::ptr_eq(kept, units));
            if stays {
                self.nested_walks.0.borrow_mut().insert(
                    address,
                    Places {
                        units: Arc::clone(units),
                        groups: groups.clone(),
                    },
                );
            }
            groups
        });
        let Some(groups) = groups else {
            return all;
        };
        let next = groups.partition_point(|group| group.start <= lo);
        let start = match groups[..next].last() {
            Some(group) if group.last >= lo => group.start,
            _ => groups.get(next).map_or(units.len(), |group| group.start),
        };
        WalkRange {
            start,
            end: if lo < hi { hi } else { 0 },
            groups: Some(groups),
        }
    }

    /// The same steps as in `mixed_nested_flow_extra_for_height`, for groups outside of the fragment.
    fn groups(&self, cell: &Cell, units: &[CellUnit]) -> Option<Vec<Group>> {
        let mut groups = Vec::new();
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
                        next: (units[at + run..].iter())
                            .position(|unit| unit.mixed_nested_fragment)
                            .map_or(units.len(), |more| at + run + more),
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
            });
        }
        Some(groups)
    }
}
