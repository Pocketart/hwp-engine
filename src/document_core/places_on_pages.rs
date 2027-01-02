//! The places of the lines in a saved file.
//!
//! Hancom's program saves for each line its place on its page or in its column. The first line there has the place 0,
//! or the space before its paragraph. While a person edits, the lines of this engine keep the count of the opened file,
//! and the layout knows from other marks where a page starts. A file has no such marks. So the copy to save gets the
//! places from the pages on the screen. Without this, the opened file has the page breaks from before the edit.

use std::collections::HashMap;

use crate::document_core::DocumentCore;
use crate::model::control::Control;
use crate::model::document::Document;
use crate::model::paragraph::Paragraph;
use crate::model::table::Table;
use crate::renderer::composer::line_flow_advance_hu;
use crate::renderer::float_placement::is_para_topbottom_float;
use crate::renderer::layout::control_line_seg_index;
use crate::renderer::pagination::{PageItem, PaginationResult};
use crate::renderer::px_to_hwpunit;
use crate::renderer::render_tree::{RenderNode, RenderNodeType};

/// A place on the screen comes from pixels. A smaller difference from the place of the file is no movement.
const ROUNDING: i32 = 4;
const ONE_PIXEL: u32 = 75;

/// The new places of the lines of one paragraph.
pub(crate) struct LinePlaces {
    section: usize,
    para: usize,
    places: Vec<i32>,
}

/// The new height of a table. A divided table has the height of its first part in the file.
pub(crate) struct TableHeight {
    section: usize,
    para: usize,
    control: usize,
    height: u32,
}

/// What the copy to save gets from the pages on the screen.
#[derive(Default)]
pub(crate) struct OnPages {
    lines: Vec<LinePlaces>,
    tables: Vec<TableHeight>,
}

impl OnPages {
    pub(crate) fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.tables.is_empty()
    }
}

/// A column of a page.
struct Frame {
    /// The page, counted from the first page of the section.
    page: usize,
    /// The top of the text (px).
    top: f64,
    /// The rest of a divided table is above the first line.
    below_table: bool,
}

/// For each paragraph the lines that start a new piece, and the number of the column of this piece.
type Pieces = Vec<Vec<(usize, usize)>>;

fn frames_of_lines(paragraphs: &[Paragraph], result: &PaginationResult) -> (Vec<Frame>, Pieces) {
    let mut frames = Vec::new();
    let mut all: Pieces = vec![Vec::new(); paragraphs.len()];
    let columns = (result.pages.iter().enumerate()).flat_map(|(page, content)| {
        content
            .column_contents
            .iter()
            .map(move |column| (page, content, column))
    });
    for (page, content, column) in columns.filter(|(_, _, column)| !column.endnote_flow) {
        let number = frames.len();
        let layout = column.zone_layout.as_ref().unwrap_or(&content.layout);
        let area = layout.column_areas.get(usize::from(column.column_index));
        frames.push(Frame {
            page,
            top: area.map_or(layout.body_area.y, |area| area.y) + column.zone_y_offset,
            below_table: matches!(
                column.items.first(),
                Some(PageItem::PartialTable {
                    is_continuation: true,
                    ..
                })
            ),
        });
        for item in &column.items {
            let (para, line) = match item {
                PageItem::FullParagraph { para_index } => (*para_index, 0),
                PageItem::PartialParagraph {
                    para_index,
                    start_line,
                    ..
                } => (*para_index, *start_line),
                PageItem::Table {
                    para_index,
                    control_index,
                }
                | PageItem::Shape {
                    para_index,
                    control_index,
                }
                | PageItem::PartialTable {
                    para_index,
                    control_index,
                    is_continuation: false,
                    ..
                } => {
                    let Some(para) = paragraphs.get(*para_index) else {
                        continue;
                    };
                    let in_text = match para.controls.get(*control_index) {
                        Some(Control::Table(table)) => table.common.treat_as_char,
                        Some(Control::Picture(picture)) => picture.common.treat_as_char,
                        Some(Control::Shape(shape)) => shape.common().treat_as_char,
                        _ => false,
                    };
                    let line = in_text
                        .then(|| control_line_seg_index(para, *control_index))
                        .flatten();
                    (*para_index, line.unwrap_or(0))
                }
                _ => continue,
            };
            if let Some(pieces) = all.get_mut(para) {
                if pieces.iter().all(|(known, _)| *known != line) {
                    pieces.push((line, number));
                }
            }
        }
    }
    for pieces in &mut all {
        pieces.sort_unstable();
    }
    (frames, all)
}

/// A table or a picture of this paragraph can be above its first line.
fn has_object_above_text(para: &Paragraph) -> bool {
    para.controls.iter().any(|control| {
        let common = match control {
            Control::Table(table) => &table.common,
            Control::Picture(picture) => &picture.common,
            Control::Shape(shape) => shape.common(),
            _ => return false,
        };
        is_para_topbottom_float(common)
    })
}

/// The top of each line of the body text on a page (px). The key is the paragraph and the line.
fn tops_of_lines(
    node: &RenderNode,
    paragraphs: &[Paragraph],
    tops: &mut HashMap<(usize, usize), f64>,
) {
    match &node.node_type {
        RenderNodeType::Table(table) => {
            // A table in a line can be all that the line has.
            let owner = (table.para_index.zip(table.control_index))
                .and_then(|(para, control)| Some((para, control, paragraphs.get(para)?)));
            if let Some((para, control, host)) = owner {
                if let Some(Control::Table(inner)) = host.controls.get(control) {
                    if inner.common.treat_as_char {
                        let line = control_line_seg_index(host, control).unwrap_or(0);
                        let margin = f64::from(inner.outer_margin_top) / f64::from(ONE_PIXEL);
                        tops.entry((para, line)).or_insert(node.bbox.y - margin);
                    }
                }
            }
            return;
        }
        RenderNodeType::Header
        | RenderNodeType::Footer
        | RenderNodeType::MasterPage
        | RenderNodeType::FootnoteArea
        | RenderNodeType::TextBox => return,
        RenderNodeType::TextLine(line) => {
            if let Some(para) = line.para_index {
                let line = line.line_index.unwrap_or(0) as usize;
                let top = tops.entry((para, line)).or_insert(node.bbox.y);
                *top = top.min(node.bbox.y);
            }
        }
        _ => {}
    }
    for child in &node.children {
        tops_of_lines(child, paragraphs, tops);
    }
}

fn sum_of_rows(rows: &[u32], table: &Table) -> u32 {
    let gap = u32::try_from(table.cell_spacing).unwrap_or(0);
    rows.iter().map(|row| row + gap).sum()
}

/// The height of the cells of a table on a page (px).
fn height_of_cells(node: &RenderNode, para: usize, control: usize) -> Option<f64> {
    if let RenderNodeType::Table(table) = &node.node_type {
        if (table.para_index, table.control_index) != (Some(para), Some(control)) {
            return None;
        }
        let cells = node.children.iter().filter_map(|child| {
            matches!(child.node_type, RenderNodeType::TableCell(_))
                .then_some(child.bbox.y + child.bbox.height)
        });
        return cells.reduce(f64::max).map(|bottom| bottom - node.bbox.y);
    }
    (node.children.iter()).find_map(|child| height_of_cells(child, para, control))
}

impl DocumentCore {
    /// The paragraphs and the tables whose saved places and heights are not those of the pages.
    pub(crate) fn places_on_pages(&self) -> OnPages {
        let mut found = OnPages::default();
        for (section, result) in self.pagination.iter().enumerate() {
            let Some(content) = self.document.sections.get(section) else {
                continue;
            };
            let paragraphs = &content.paragraphs;
            let moved = self.section_layout_profile(section).session_edited();
            let edited = self.render_normalization.edited.contains(&section);
            if moved || edited && content.raw_stream.is_none() {
                self.places_in_section(section, paragraphs, result, &mut found.lines);
            }
            self.table_heights_in_section(section, paragraphs, result, moved, &mut found.tables);
        }
        found
    }

    fn places_in_section(
        &self,
        section: usize,
        paragraphs: &[Paragraph],
        result: &PaginationResult,
        found: &mut Vec<LinePlaces>,
    ) {
        let spacing = |para: &Paragraph| {
            let style = self.styles.para_styles.get(para.para_shape_id as usize);
            style.map_or((0, 0), |style| {
                let hwp = |px: f64| px_to_hwpunit(px, self.dpi);
                (hwp(style.spacing_before), hwp(style.spacing_after))
            })
        };
        let (frames, pieces) = frames_of_lines(paragraphs, result);
        let first_page = self.global_page_base_for_section(section);
        let mut page_of_tops = usize::MAX;
        let mut tops = HashMap::new();
        let mut on_screen = |frame: &Frame, para: usize, line: usize| {
            if page_of_tops != frame.page {
                page_of_tops = frame.page;
                tops.clear();
                if let Ok(tree) = self.build_page_tree(first_page + frame.page as u32) {
                    tops_of_lines(&tree.root, paragraphs, &mut tops);
                }
            }
            (tops.get(&(para, line))).map(|top| px_to_hwpunit(top - frame.top, self.dpi))
        };
        // Of the line before: its column, its old place, its end before and after the change, and the space after its
        // paragraph.
        let mut before: Option<(usize, i32, i32, i32, i32)> = None;
        let mut frame = 0;
        for (index, para) in paragraphs.iter().enumerate() {
            let (above, below) = spacing(para);
            let text_only = para.controls.is_empty();
            let object_above = has_object_above_text(para);
            let mut places = Vec::with_capacity(para.line_segs.len());
            for (number, line) in para.line_segs.iter().enumerate() {
                let piece = pieces[index]
                    .iter()
                    .rev()
                    .find(|(start, _)| *start <= number);
                frame = piece.map_or(frame, |(_, column)| frame.max(*column));
                let old = line.vertical_pos;
                let gap = if number == 0 { above } else { 0 };
                let place = match before {
                    None => old,
                    Some((column, old_start, old_end, end, after)) => {
                        let after = if number == 0 { after } else { 0 };
                        let has_object = number == 0 && object_above;
                        // Two lines beside an object have the same place.
                        let beside = number > 0 && old == old_start;
                        let was_first = old < old_end && (old == 0 || old == gap) && !beside;
                        let by_count = if column != frame {
                            // The line is the first one of its page or column.
                            if was_first {
                                old
                            } else if has_object {
                                // The space above the line, without the space after the paragraph before it.
                                let lead = if old < old_end {
                                    old
                                } else {
                                    old - old_end - after
                                };
                                lead.max(gap)
                            } else {
                                gap
                            }
                        } else if was_first || old < old_start {
                            // The line was the first one of a page before the edit. It is below the other line now.
                            let lead = if has_object { old.max(gap) } else { gap };
                            end.saturating_add(after).saturating_add(lead)
                        } else {
                            end.saturating_add(old - old_end)
                        };
                        let first = column != frame;
                        // The rest of the table has no place in the file, so only the screen knows the place below it.
                        let screen = (first && frames[frame].below_table)
                            .then(|| on_screen(&frames[frame], index, number))
                            .flatten();
                        match screen {
                            Some(screen) if (screen - old).abs() <= ROUNDING => old,
                            Some(screen) => screen,
                            None => by_count,
                        }
                    }
                };
                let advance = line_flow_advance_hu(line, text_only);
                before = Some((
                    frame,
                    old,
                    old.saturating_add(advance),
                    place.saturating_add(advance),
                    below,
                ));
                places.push(place);
            }
            let changed = (para.line_segs.iter().zip(&places))
                .any(|(line, place)| line.vertical_pos != *place);
            // A file can get the places from the opened file instead of those of the lines.
            let old = para.source_line_seg_vertical_pos.as_ref();
            if changed || old.is_some_and(|old| *old != places) {
                found.push(LinePlaces {
                    section,
                    para: index,
                    places,
                });
            }
        }
    }

    /// The saved height of this table is that of its first part.
    pub(crate) fn moved_table_had_a_part(&self, table: &Table) -> bool {
        sum_of_rows(&table.get_row_heights(), table) > table.common.height.saturating_add(ONE_PIXEL)
    }

    fn table_heights_in_section(
        &self,
        section: usize,
        paragraphs: &[Paragraph],
        result: &PaginationResult,
        all: bool,
        found: &mut Vec<TableHeight>,
    ) {
        let first_page = self.global_page_base_for_section(section);
        for (page, content) in result.pages.iter().enumerate() {
            let mut tree = None;
            for item in (content.column_contents.iter()).flat_map(|column| &column.items) {
                let (para, control, end_row) = match item {
                    PageItem::Table {
                        para_index,
                        control_index,
                    } => (*para_index, *control_index, None),
                    PageItem::PartialTable {
                        para_index,
                        control_index,
                        is_continuation: false,
                        end_row,
                        end_cut,
                        ..
                    } => (
                        *para_index,
                        *control_index,
                        Some(end_cut.is_empty().then_some(*end_row)),
                    ),
                    _ => continue,
                };
                let Some(Control::Table(table)) = paragraphs
                    .get(para)
                    .and_then(|para| para.controls.get(control))
                else {
                    continue;
                };
                if table.common.treat_as_char {
                    continue;
                }
                // With the saved rules, only an edit in a table changes its height.
                if !all
                    && (end_row.is_none()
                        || !(self.has_cell_text_of_an_edit(table)
                            || self.table_text_reflowed_path_exists(section, para, control)))
                {
                    continue;
                }
                let rows = table.get_row_heights();
                let sum = |rows: &[u32]| sum_of_rows(rows, table);
                // A whole table with the height of a part was a divided one before the edit.
                if end_row.is_none()
                    && sum(&rows) <= table.common.height.saturating_add(ROUNDING as u32)
                {
                    continue;
                }
                let tree =
                    tree.get_or_insert_with(|| self.build_page_tree(first_page + page as u32).ok());
                let Some(height) = (tree.as_ref())
                    .and_then(|tree| height_of_cells(&tree.root, para, control))
                    .map(|height| px_to_hwpunit(height, self.dpi).max(0) as u32)
                else {
                    continue;
                };
                let full_rows =
                    sum(&rows[..end_row.flatten().unwrap_or(rows.len()).min(rows.len())]);
                let same = |a: u32, b: u32| a.abs_diff(b) <= ONE_PIXEL;
                let ends_with_row = end_row != Some(None) && same(full_rows, height);
                let height = if ends_with_row { full_rows } else { height };
                if height > 0 && !same(height, table.common.height)
                    || ends_with_row && height != table.common.height
                {
                    found.push(TableHeight {
                        section,
                        para,
                        control,
                        height,
                    });
                }
            }
        }
    }

    pub(crate) fn write_places_on_pages(document: &mut Document, found: &OnPages) {
        for table in &found.tables {
            let Some(content) = document.sections.get_mut(table.section) else {
                continue;
            };
            content.raw_stream = None;
            let control = (content.paragraphs.get_mut(table.para))
                .and_then(|para| para.controls.get_mut(table.control));
            if let Some(Control::Table(owner)) = control {
                owner.sync_ctrl_height(table.height);
            }
        }
        for LinePlaces {
            section,
            para,
            places,
        } in &found.lines
        {
            let Some(content) = document.sections.get_mut(*section) else {
                continue;
            };
            content.raw_stream = None;
            let Some(para) = content.paragraphs.get_mut(*para) else {
                continue;
            };
            for (line, place) in para.line_segs.iter_mut().zip(places) {
                line.vertical_pos = *place;
            }
            if para.source_line_seg_vertical_pos.is_some() {
                para.source_line_seg_vertical_pos = Some(places.clone());
            }
        }
    }
}
