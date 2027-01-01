//! `정렬`: sorts lines of text, or rows of a table. A line moves with its format.

use std::cmp::Ordering;

use super::sort_order::{field_of, fields_of, SortKind, SortOptions, SortValue};
use super::text_table::{has_objects, Separator, TextRange};
use crate::document_core::queries::bookmark_query::BookmarkPlace;
use crate::document_core::DocumentCore;
use crate::error::HwpError;
use crate::model::control::Control;
use crate::model::event::DocumentEvent;
use crate::model::paragraph::Paragraph;
use crate::model::table::{Cell, Table};

/// What a sort compares first, second and third.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SortKey {
    /// 0 is the whole line. A field is a part of a line between two separators, or a cell of a row.
    pub field: usize,
    pub kind: SortKind,
}

/// The lines or the rows that a sort moves.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum SortPart {
    Lines {
        range: TextRange,
        separator: Separator,
        /// Some separators without text between them are one separator.
        join: bool,
    },
    /// Rows of the table `control` in the paragraph of `place`: the first row, the first column, the last row and the
    /// last column. Without them, all rows.
    Rows {
        place: BookmarkPlace,
        control: usize,
        cells: Option<[u16; 4]>,
    },
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sort {
    pub part: SortPart,
    pub keys: Vec<SortKey>,
    #[serde(default)]
    pub options: SortOptions,
}

/// Why a part cannot be sorted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Problem {
    /// It has fewer than two lines.
    Lines,
    /// Cells of its rows are merged, and the rows do not have the same form.
    Form,
}

/// The rows of a table that a sort moves, and the numbers of their cells from left to right.
struct Rows {
    rows: Vec<u16>,
    cells: Vec<Vec<usize>>,
}

fn invalid(message: &str) -> HwpError {
    HwpError::RenderError(message.to_string())
}

fn text_of(cell: &Cell) -> String {
    let lines: Vec<&str> = cell.paragraphs.iter().map(|p| p.text.as_str()).collect();
    lines.join("\n")
}

/// The rows of a block. A header row stays at the top.
fn rows_of(table: &Table, cells: Option<[u16; 4]>) -> Result<Rows, Problem> {
    let all = [
        0,
        0,
        table.row_count.saturating_sub(1),
        table.col_count.saturating_sub(1),
    ];
    let [top, left, bottom, right] = cells.unwrap_or(all);
    let mut rows = Rows {
        rows: Vec::new(),
        cells: Vec::new(),
    };
    let mut form: Option<Vec<(u16, u16)>> = None;
    for row in top..=bottom.min(all[2]) {
        let mut found: Vec<usize> = (0..table.cells.len())
            .filter(|&index| {
                let cell = &table.cells[index];
                let (end_row, end_col) = (cell.row + cell.row_span, cell.col + cell.col_span);
                (cell.row..end_row).contains(&row) && end_col > left && cell.col <= right
            })
            .collect();
        found.sort_by_key(|&index| table.cells[index].col);
        if !found.is_empty() && found.iter().all(|&index| table.cells[index].is_header) {
            continue;
        }
        let spans = found.iter().map(|&index| &table.cells[index]);
        if (spans.clone()).any(|cell| cell.row_span > 1 || cell.col < left) {
            return Err(Problem::Form);
        }
        let spans: Vec<(u16, u16)> = spans.map(|cell| (cell.col, cell.col_span)).collect();
        if form.get_or_insert_with(|| spans.clone()) != &spans {
            return Err(Problem::Form);
        }
        rows.rows.push(row);
        rows.cells.push(found);
    }
    if rows.rows.len() < 2 {
        return Err(Problem::Lines);
    }
    Ok(rows)
}

/// The new order of lines: for each place, the number of the line that goes there. Equal lines keep their order.
fn order(lines: &[Vec<SortValue>]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by(|&a, &b| {
        let mut keys = lines[a].iter().zip(&lines[b]);
        keys.find_map(|(a, b)| Some(a.compare(b)).filter(|o| o.is_ne()))
            .unwrap_or(Ordering::Equal)
    });
    order
}

impl DocumentCore {
    /// What the dialog shows before a sort: the number of lines, and the text of each field in the first one.
    ///
    /// Gives `{"lines":…,"fields":["…"]}`, or `{"problem":"lines"}` or `{"problem":"form"}`.
    pub fn sort_info_native(&mut self, part: &SortPart) -> Result<String, HwpError> {
        let (lines, fields) = match part {
            SortPart::Lines {
                range,
                separator,
                join,
            } => {
                let (first, last) = self.lines_to_sort(range)?;
                let (list, _) = self.bookmark_list_mut(&range.place)?;
                let fields: Vec<Vec<&str>> = list[first..=last]
                    .iter()
                    .map(|line| fields_of(&line.text, separator, *join))
                    .collect();
                let count = fields.iter().map(Vec::len).max().unwrap_or(0);
                // A short line does not have a text for each field.
                let text = |field: usize| fields.iter().find_map(|line| line.get(field).copied());
                let names = (0..count).map(|field| text(field).unwrap_or("").to_string());
                (last + 1 - first, names.collect())
            }
            SortPart::Rows {
                place,
                control,
                cells,
            } => {
                let table = self.table_of_place(place, *control)?;
                let rows = match rows_of(table, *cells) {
                    Ok(rows) => rows,
                    Err(problem) => return Ok(problem_json(problem)),
                };
                // The header has the names of the columns.
                let above = rows.rows[0].checked_sub(1);
                let names = rows.cells[0].iter().map(|&index| {
                    let cell = &table.cells[index];
                    let header = above.and_then(|row| table.cell_at(row, cell.col));
                    text_of(header.filter(|cell| cell.is_header).unwrap_or(cell))
                });
                (rows.rows.len(), names.collect::<Vec<String>>())
            }
        };
        if lines < 2 {
            return Ok(problem_json(Problem::Lines));
        }
        Ok(serde_json::json!({ "lines": lines, "fields": fields }).to_string())
    }

    /// Sorts lines or rows. The first key with a difference decides.
    ///
    /// Gives `{"ok":true,"moved":…}`, with the number of lines that have a new place.
    pub fn sort_native(&mut self, sort: &Sort) -> Result<String, HwpError> {
        if sort.keys.is_empty() {
            return Err(invalid("The sort has no key"));
        }
        let moved = match &sort.part {
            SortPart::Lines {
                range,
                separator,
                join,
            } => self.sort_lines(range, separator, *join, sort)?,
            SortPart::Rows {
                place,
                control,
                cells,
            } => self.sort_rows(place, *control, *cells, sort)?,
        };
        Ok(crate::document_core::helpers::json_ok_with(&format!(
            "\"moved\":{moved}"
        )))
    }

    /// The first and the last paragraph. The caret at the start of a line selects nothing of it.
    fn lines_to_sort(&mut self, range: &TextRange) -> Result<(usize, usize), HwpError> {
        let (list, first) = self.bookmark_list_mut(&range.place)?;
        let last = range.end_para;
        if first > last || last >= list.len() {
            return Err(invalid("The selection is not in this text"));
        }
        let nothing = range.end == 0 && first < last;
        Ok((first, last - usize::from(nothing)))
    }

    fn sort_lines(
        &mut self,
        range: &TextRange,
        separator: &Separator,
        join: bool,
        sort: &Sort,
    ) -> Result<usize, HwpError> {
        let (first, last) = self.lines_to_sort(range)?;
        let place = &range.place;
        let (list, _) = self.bookmark_list_mut(place)?;
        let lines = &list[first..=last];
        let values: Vec<Vec<SortValue>> = lines
            .iter()
            .map(|line| {
                let value = |key: &SortKey| {
                    let text = field_of(&line.text, key.field, separator, join);
                    SortValue::new(text, key.kind, &sort.options)
                };
                sort.keys.iter().map(value).collect()
            })
            .collect();
        let order = order(&values);
        let moved = order.iter().enumerate().filter(|(to, from)| to != *from);
        let moved = moved.count();
        if moved == 0 {
            return Ok(0);
        }
        // The settings of the section and the break before the first line stay at the top.
        let mut lines = lines.to_vec();
        let mut text = lines[0].split_at(0);
        let mut top = std::mem::replace(&mut lines[0], Paragraph::default());
        (text.column_type, text.raw_break_type) = Default::default();
        lines[0] = text;
        let mut sorted: Vec<Paragraph> = order.iter().map(|&from| lines[from].clone()).collect();
        if !has_objects(&top) {
            (sorted[0].column_type, sorted[0].raw_break_type) =
                (top.column_type, top.raw_break_type);
        } else {
            top.para_shape_id = sorted[0].para_shape_id;
            top.style_id = sorted[0].style_id;
            top.merge_from(&sorted[0]);
            sorted[0] = top;
        }
        super::field_ends::order_ends(&mut sorted);
        self.replace_list(place, first..last + 1, sorted)?;
        self.settle_lines(place, first, &[], Some((first..last + 1, first..last + 1)));
        self.count_again_and_paginate(place.section);
        self.event_log.push(DocumentEvent::ContentPasted {
            section: place.section,
            para: place.para,
        });
        Ok(moved)
    }

    fn sort_rows(
        &mut self,
        place: &BookmarkPlace,
        control: usize,
        cells: Option<[u16; 4]>,
        sort: &Sort,
    ) -> Result<usize, HwpError> {
        let table = self.table_of_place(place, control)?;
        let rows = rows_of(table, cells).map_err(|_| invalid("These cells cannot be sorted"))?;
        let values: Vec<Vec<SortValue>> = rows
            .cells
            .iter()
            .map(|row| {
                let value = |key: &SortKey| {
                    let cell = row.get(key.field.saturating_sub(1));
                    let text = cell.map_or(String::new(), |&index| text_of(&table.cells[index]));
                    SortValue::new(&text, key.kind, &sort.options)
                };
                sort.keys.iter().map(value).collect()
            })
            .collect();
        let order = order(&values);
        let moved: Vec<(usize, usize)> = order
            .into_iter()
            .enumerate()
            .filter(|(to, from)| to != from)
            .collect();
        if moved.is_empty() {
            return Ok(0);
        }
        let contents: Vec<Vec<Paragraph>> = moved
            .iter()
            .flat_map(|&(_, from)| &rows.cells[from])
            .map(|&index| table.cells[index].paragraphs.clone())
            .collect();
        let changed: Vec<usize> = moved
            .iter()
            .flat_map(|&(to, _)| rows.cells[to].iter().copied())
            .collect();
        self.change_cells(place, control, |table| {
            for (&index, paragraphs) in changed.iter().zip(contents) {
                table.cells[index].paragraphs = paragraphs;
            }
            Ok(changed)
        })?;
        Ok(moved.len())
    }
}

fn problem_json(problem: Problem) -> String {
    let problem = match problem {
        Problem::Lines => "lines",
        Problem::Form => "form",
    };
    serde_json::json!({ "problem": problem }).to_string()
}
