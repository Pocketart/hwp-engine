//! 불변 표를 빌린 계산 범위에서만 살아 있는 행 탐색 결과.
//!
//! 캐시는 Weak만 보유한다. Strong 소유자는 항상 같은 Table의 borrow를
//! 함께 보유하므로 임시 표가 소멸한 뒤 주소가 재사용돼도 결과가 남지 않는다.

use crate::model::paragraph::Paragraph;
use crate::model::table::{Cell, Table};
use crate::model::HwpUnit;
use crate::renderer::float_placement::{stored_plain_opening_row_frame, StoredOpeningRowFrame};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock, Weak};

#[derive(Default)]
struct RowMembers {
    starting: Vec<usize>,
    single_by_column: Vec<usize>,
}

/// What the rules ask about all paragraphs of a cell. A cell over many pages gets the same questions for each page.
#[derive(Default)]
pub(super) struct CellFacts {
    has_saved_lines: OnceLock<bool>,
    has_controls: OnceLock<bool>,
    hosts_block_flow: OnceLock<bool>,
}

impl CellFacts {
    pub(super) fn has_saved_lines(&self, cell: &Cell) -> bool {
        *(self.has_saved_lines).get_or_init(|| super::LayoutEngine::cell_has_stored_line_segs(cell))
    }

    pub(super) fn has_controls(&self, cell: &Cell) -> bool {
        *(self.has_controls).get_or_init(|| cell.paragraphs.iter().any(|p| !p.controls.is_empty()))
    }

    pub(super) fn hosts_block_flow(&self, cell: &Cell) -> bool {
        *(self.hosts_block_flow).get_or_init(|| {
            crate::renderer::float_placement::has_reflow_block_cell_host(&cell.paragraphs)
        })
    }
}

/// Whether a cell of the table has lines that are not those of the file.
#[derive(Clone, Copy)]
pub(super) struct ChangedLines {
    pub(super) stale: bool,
    pub(super) edited: bool,
}

impl ChangedLines {
    pub(super) fn of(table: &Table) -> Self {
        let paragraphs = || table.cells.iter().flat_map(|cell| &cell.paragraphs);
        Self {
            stale: table.cells.iter().any(|cell| cell.dirty_flag)
                || paragraphs()
                    .any(|p| p.stored_text_partition_is_dirty() || p.cell_format_vpos_dirty),
            edited: paragraphs().any(|p| p.cell_lines_edited),
        }
    }
}

struct RowIndex {
    cells: Box<[CellFacts]>,
    rows: HashMap<usize, RowMembers>,
    spanning: Vec<usize>,
    raw_heights: OnceLock<Arc<Vec<HwpUnit>>>,
    declared_shrink: OnceLock<Arc<Vec<HwpUnit>>>,
    paragraph_widths: OnceLock<Arc<Vec<i32>>>,
    plain_object_row_frames: OnceLock<Option<Arc<Vec<i32>>>>,
    row_boxes_exceed_object_frame: OnceLock<bool>,
    rows_with_two_lines_at_zero: OnceLock<HashSet<usize>>,
    changed_lines: OnceLock<ChangedLines>,
    /// For a table in the body, and for a table in a cell.
    opening_row_frames: [OnceLock<Option<Arc<StoredOpeningRowFrame>>>; 2],
}

impl RowIndex {
    fn new(table: &Table) -> Self {
        let mut rows = HashMap::<usize, RowMembers>::new();
        let mut spanning = Vec::new();
        for (index, cell) in table.cells.iter().enumerate() {
            let row = rows.entry(usize::from(cell.row)).or_default();
            row.starting.push(index);
            if cell.row_span == 1 {
                row.single_by_column.push(index);
            } else if cell.row_span > 1 {
                spanning.push(index);
            }
        }
        for row in rows.values_mut() {
            // 원래 row_cut_cell_order와 같은 안정 정렬. 중복 열의 원본 순서도 보존한다.
            row.single_by_column
                .sort_by_key(|&index| table.cells[index].col);
        }
        Self {
            cells: table.cells.iter().map(|_| CellFacts::default()).collect(),
            rows,
            spanning,
            raw_heights: OnceLock::new(),
            declared_shrink: OnceLock::new(),
            paragraph_widths: OnceLock::new(),
            plain_object_row_frames: OnceLock::new(),
            row_boxes_exceed_object_frame: OnceLock::new(),
            rows_with_two_lines_at_zero: OnceLock::new(),
            changed_lines: OnceLock::new(),
            opening_row_frames: Default::default(),
        }
    }
}

pub(crate) struct TableRows<'a> {
    table: &'a Table,
    index: Arc<RowIndex>,
}

// Drop glue alone does not keep the Table borrow live: NLL may end it after
// the last field use while the Arc still owns an index. An explicit destructor
// makes drop checking retain that borrow until this strong owner is dropped.
impl Drop for TableRows<'_> {
    fn drop(&mut self) {}
}

impl TableRows<'_> {
    /// None: the cell is a copy, or it belongs to another table.
    pub(super) fn facts(&self, cell: &Cell) -> Option<&CellFacts> {
        let start = self.table.cells.as_ptr() as usize;
        let index = (std::ptr::from_ref(cell) as usize).checked_sub(start)? / size_of::<Cell>();
        let same = std::ptr::eq(self.table.cells.get(index)?, cell);
        same.then(|| &self.index.cells[index])
    }

    pub(super) fn starting(&self, row: usize) -> &[usize] {
        self.index
            .rows
            .get(&row)
            .map_or(&[], |members| &members.starting)
    }

    pub(super) fn single_by_column(&self, row: usize) -> &[usize] {
        self.index
            .rows
            .get(&row)
            .map_or(&[], |members| &members.single_by_column)
    }

    pub(super) fn spanning(&self) -> &[usize] {
        &self.index.spanning
    }

    pub(super) fn raw_heights(&self) -> Arc<Vec<HwpUnit>> {
        Arc::clone(
            self.index
                .raw_heights
                .get_or_init(|| Arc::new(self.table.get_raw_row_heights())),
        )
    }

    /// 표 전체에서 해석한 문단 프레임 소유 폭을 같은 borrow 범위에서 재사용한다.
    pub(super) fn paragraph_widths(&self) -> Arc<Vec<i32>> {
        Arc::clone(
            self.index
                .paragraph_widths
                .get_or_init(|| Arc::new(self.table.paragraph_frame_owner_widths())),
        )
    }

    /// 표 전체 저장 행 상자에서 얻는 개체 행 프레임. 행마다 묻지만 표 단위 사실이다.
    pub(super) fn plain_object_row_frames(&self) -> Option<Arc<Vec<i32>>> {
        self.index
            .plain_object_row_frames
            .get_or_init(|| {
                crate::renderer::float_placement::stored_plain_object_row_frame_heights(self.table)
                    .map(Arc::new)
            })
            .clone()
    }

    /// 저장 행 상자 합이 개체 높이를 넘는지(조각 증거). 셀마다 묻지만 표 단위 사실이다.
    pub(super) fn row_boxes_exceed_object_frame(&self) -> bool {
        *self
            .index
            .row_boxes_exceed_object_frame
            .get_or_init(|| super::LayoutEngine::stored_row_boxes_exceed_object_frame(self.table))
    }

    /// Whether a cell of this row has two lines of one paragraph that both start at 0, as at the start of a page.
    pub(super) fn has_two_lines_at_zero(&self, row: usize) -> bool {
        let rows = (self.index.rows_with_two_lines_at_zero).get_or_init(|| {
            let twice = |p: &Paragraph| {
                (p.line_segs.windows(2)).any(|l| l[0].vertical_pos == 0 && l[1].vertical_pos == 0)
            };
            let cells = self.table.cells.iter().filter(|cell| cell.row_span == 1);
            cells
                .filter(|cell| cell.paragraphs.iter().any(twice))
                .map(|cell| usize::from(cell.row))
                .collect()
        });
        rows.contains(&row)
    }

    pub(super) fn changed_lines(&self) -> ChangedLines {
        *(self.index.changed_lines).get_or_init(|| ChangedLines::of(self.table))
    }

    /// The saved frame of the first rows. Each row asks for it, but it is a fact of the table.
    pub(super) fn opening_row_frame(
        &self,
        cell_hosted: bool,
    ) -> Option<Arc<StoredOpeningRowFrame>> {
        self.index.opening_row_frames[usize::from(cell_hosted)]
            .get_or_init(|| stored_plain_opening_row_frame(self.table, cell_hosted).map(Arc::new))
            .clone()
    }

    pub(super) fn declared_shrink(&self) -> Arc<Vec<HwpUnit>> {
        Arc::clone(
            self.index
                .declared_shrink
                .get_or_init(|| Arc::new(self.table.rowspan_declared_overflow_shrink())),
        )
    }
}

#[derive(Default)]
pub(super) struct TableRowIndexCache {
    entries: RefCell<HashMap<usize, Weak<RowIndex>>>,
}

impl TableRowIndexCache {
    pub(super) fn lookup<'a>(&self, table: &'a Table) -> Option<TableRows<'a>> {
        let key = table as *const Table as usize;
        let index = self.entries.borrow().get(&key)?.upgrade()?;
        Some(TableRows { table, index })
    }

    pub(super) fn scope<'a>(&self, table: &'a Table) -> TableRows<'a> {
        if let Some(rows) = self.lookup(table) {
            return rows;
        }
        let index = Arc::new(RowIndex::new(table));
        self.entries
            .borrow_mut()
            .insert(table as *const Table as usize, Arc::downgrade(&index));
        TableRows { table, index }
    }

    pub(super) fn clear(&self) {
        self.entries.borrow_mut().clear();
    }
}
