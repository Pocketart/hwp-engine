//! The columns of a section: their number, widths, gaps, direction and the line between them.
//!
//! The columns of a page can have different widths. Then a paragraph must have the lines of the column in
//! which it is. The layout decides the column, and the lines decide the layout. Thus `fit_lines_to_columns`
//! repeats both, until each line has the width of its column. `balance_columns` does the same for the height of the
//! columns on the last page.

use super::super::helpers::json_ok;
use crate::document_core::DocumentCore;
use crate::error::HwpError;
use crate::model::control::Control;
use crate::model::memo_shape::{color_from_hex, color_hex};
use crate::model::page::{ColumnDef, ColumnDirection, ColumnType};
use crate::model::paragraph::{ColumnBreakType, LineSeg, Paragraph};
use crate::renderer::column_widths::ColumnWidths;
use crate::renderer::composer::line_flow_advance_hu;
use crate::renderer::page_layout::PageLayoutInfo;
use crate::renderer::pagination::PageItem;
use crate::renderer::{hwpunit_to_px, px_to_hwpunit};
use std::sync::Arc;

/// The file stores the widths and the gaps as parts of this number.
const WHOLE: i64 = 32768;
/// Hancom's program permits no column that is less than 10 mm wide.
const LEAST_WIDTH: i64 = 2835;
/// If the first wrong paragraph is the same in so many rounds, it takes the lines of the narrow column.
const SAME_PLACE_ROUNDS: usize = 4;
const MOST_ROUNDS: usize = 100;

fn refused(message: impl Into<String>) -> HwpError {
    HwpError::RenderError(message.into())
}

/// Parts of `WHOLE` for the widths and the gaps. As in Hancom's program, each part is rounded down, and the
/// last column takes the rest.
fn parts(columns: &[(i64, i64)]) -> Option<(Vec<i16>, Vec<i16>)> {
    let total: i64 = columns.iter().map(|(width, gap)| width + gap).sum();
    let mut widths: Vec<i64> = columns
        .iter()
        .map(|(width, _)| width * WHOLE / total)
        .collect();
    let gaps: Vec<i64> = columns.iter().map(|(_, gap)| gap * WHOLE / total).collect();
    let rest = WHOLE - widths.iter().chain(&gaps).sum::<i64>();
    *widths.last_mut()? += rest;
    let short = |parts: Vec<i64>| -> Option<Vec<i16>> {
        parts
            .into_iter()
            .map(|part| i16::try_from(part).ok())
            .collect()
    };
    let widths = short(widths).filter(|widths| widths.iter().all(|width| *width > 0))?;
    Some((widths, short(gaps)?))
}

/// A file has the place 0 for the first line of each column, and the page layout starts a column there. After an
/// edit, that line can be in another place. So this gives all lines one count through all columns. Returns true if a
/// line moved.
fn count_places_through_columns(paragraphs: &mut [Paragraph]) -> bool {
    let (mut before, mut end, mut added, mut moved) = (i32::MIN, 0, 0, false);
    for para in paragraphs {
        let text_only = para.controls.is_empty();
        let beside: Vec<usize> = (para.line_segs.windows(2).enumerate())
            .filter(|(_, two)| two[1].is_beside(&two[0]))
            .map(|(index, _)| index + 1)
            .collect();
        for (index, line) in para.line_segs.iter_mut().enumerate() {
            // The lines that this engine made count from 0 in each paragraph.
            if line.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY != 0 {
                continue;
            }
            if line.vertical_pos < before || beside.contains(&index) {
                added = end - line.vertical_pos;
                if index > 0 {
                    line.tag |= LineSeg::TAG_FIRST_LINE_OF_COLUMN;
                }
            }
            before = line.vertical_pos;
            moved |= added != 0;
            line.vertical_pos += added;
            end = line.vertical_pos + line_flow_advance_hu(line, text_only);
        }
    }
    moved
}

/// Hancom's program made a line of this paragraph, and no edit folded it again.
fn has_saved_lines(para: &Paragraph) -> bool {
    let saved = |line: &LineSeg| line.tag & LineSeg::TAG_IMPLEMENTATION_PROPERTY == 0;
    para.line_segs.iter().any(saved)
}

/// The lines before `end` are in a column of `width` (px).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Piece {
    width: f64,
    end: usize,
}

/// The last page of a section with balanced columns.
struct PageToBalance {
    page: usize,
    /// The first paragraph of this page.
    first: usize,
    /// The width of each column, and the height of its text (px).
    columns: Vec<(f64, f64)>,
    /// The height of the lowest line (px).
    line: f64,
}

impl DocumentCore {
    /// The columns of the section as JSON. All sizes are HWPUNIT.
    pub fn get_column_layout_native(&self, section_idx: usize) -> Result<String, HwpError> {
        let section = self
            .document
            .sections
            .get(section_idx)
            .ok_or_else(|| refused(format!("구역 인덱스 {section_idx} 범위 초과")))?;
        let def = Self::find_initial_column_def(&section.paragraphs);
        let layout = PageLayoutInfo::from_page_def(&section.section_def.page_def, &def, self.dpi);
        let hwp = |px: f64| px_to_hwpunit(px, self.dpi);
        let areas = &layout.column_areas;
        let columns: Vec<String> = areas
            .iter()
            .enumerate()
            .map(|(index, area)| {
                let gap = areas
                    .get(index + 1)
                    .map_or(0, |next| hwp(next.x - area.x - area.width));
                format!("{{\"width\":{},\"gap\":{gap}}}", hwp(area.width))
            })
            .collect();
        Ok(format!(
            "{{\"columnCount\":{},\"columnType\":{},\"sameWidth\":{},\"spacing\":{},\"direction\":{},\"bodyWidth\":{},\"columns\":[{}],\"separatorType\":{},\"separatorWidth\":{},\"separatorColor\":\"{}\"}}",
            def.column_count,
            match def.column_type {
                ColumnType::Normal => 0,
                ColumnType::Distribute => 1,
                ColumnType::Parallel => 2,
            },
            def.same_width,
            def.spacing,
            match def.direction {
                ColumnDirection::LeftToRight => 0,
                ColumnDirection::RightToLeft => 1,
                ColumnDirection::Mirror => 2,
            },
            hwp(layout.body_area.width),
            columns.join(","),
            def.separator_type,
            def.separator_width,
            color_hex(def.separator_color),
        ))
    }

    /// Changes the columns of the section. A key that is not in `json` keeps its value.
    ///
    /// `columns` is a list of `{width, gap}`. Only the ratio of these numbers counts, because the file stores
    /// parts of the width of the text. Without `columns`, all columns have the same width and `spacing`
    /// between them.
    pub fn set_column_layout_native(
        &mut self,
        section_idx: usize,
        json: &str,
    ) -> Result<String, HwpError> {
        let section = self
            .document
            .sections
            .get(section_idx)
            .ok_or_else(|| refused(format!("구역 인덱스 {section_idx} 범위 초과")))?;
        let value: serde_json::Value = serde_json::from_str(json)
            .ok()
            .filter(serde_json::Value::is_object)
            .ok_or_else(|| refused("단 설정은 JSON 객체여야 합니다"))?;
        let number = |key: &str, most: i64| -> Result<Option<i64>, HwpError> {
            match value.get(key) {
                None => Ok(None),
                Some(found) => found
                    .as_i64()
                    .filter(|number| (0..=most).contains(number))
                    .map(Some)
                    .ok_or_else(|| refused(format!("단 설정 {key} 값이 맞지 않습니다"))),
            }
        };

        let mut def = Self::find_initial_column_def(&section.paragraphs);
        if let Some(kind) = number("columnType", 2)? {
            def.column_type = match kind {
                1 => ColumnType::Distribute,
                2 => ColumnType::Parallel,
                _ => ColumnType::Normal,
            };
        }
        if let Some(direction) = number("direction", 2)? {
            def.direction = match direction {
                1 => ColumnDirection::RightToLeft,
                2 => ColumnDirection::Mirror,
                _ => ColumnDirection::LeftToRight,
            };
        }
        if let Some(kind) = number("separatorType", 17)? {
            def.separator_type = kind as u8;
        }
        if let Some(width) = number("separatorWidth", 15)? {
            def.separator_width = width as u8;
        }
        if let Some(color) = value.get("separatorColor") {
            def.separator_color = color
                .as_str()
                .and_then(color_from_hex)
                .ok_or_else(|| refused("단 구분선 색은 #RRGGBB여야 합니다"))?;
        }

        let count = number("columnCount", i64::from(u8::MAX))?
            .unwrap_or(i64::from(def.column_count))
            .max(1);
        let spacing = number("spacing", i64::from(i16::MAX))?.unwrap_or(i64::from(def.spacing));
        let body = PageLayoutInfo::from_page_def(
            &section.section_def.page_def,
            &ColumnDef::default(),
            self.dpi,
        );
        let body_width = i64::from(px_to_hwpunit(body.body_area.width, self.dpi));
        def.widths.clear();
        def.gaps.clear();
        match value.get("columns").and_then(serde_json::Value::as_array) {
            Some(columns) if count > 1 => {
                let size = |column: &serde_json::Value, key: &str| {
                    column.get(key).and_then(serde_json::Value::as_i64)
                };
                let mut sizes: Vec<(i64, i64)> = columns
                    .iter()
                    .filter_map(|column| Some((size(column, "width")?, size(column, "gap")?)))
                    .filter(|(width, gap)| {
                        (1..1 << 24).contains(width) && (0..1 << 24).contains(gap)
                    })
                    .collect();
                if sizes.len() != columns.len() || sizes.len() != count as usize {
                    return Err(refused("단마다 너비와 간격이 하나씩 있어야 합니다"));
                }
                // Nothing is after the last column.
                sizes[count as usize - 1].1 = 0;
                let total: i64 = sizes.iter().map(|(width, gap)| width + gap).sum();
                if sizes
                    .iter()
                    .any(|(width, _)| width * body_width < LEAST_WIDTH * total)
                {
                    return Err(refused("단 너비는 10mm 이상이어야 합니다"));
                }
                let (widths, gaps) =
                    parts(&sizes).ok_or_else(|| refused("단 너비가 너무 작습니다"))?;
                (def.widths, def.gaps) = (widths, gaps);
                def.same_width = false;
                def.proportional_widths = true;
            }
            _ => {
                if count > 1 && (body_width - spacing * (count - 1)) / count < LEAST_WIDTH {
                    return Err(refused("단 너비는 10mm 이상이어야 합니다"));
                }
                def.same_width = true;
                def.proportional_widths = false;
            }
        }
        def.column_count = count as u16;
        def.spacing = spacing as i16;
        // The save writes `raw_attr` instead of the fields if it is not 0.
        def.raw_attr = 0;
        self.replace_column_def(section_idx, def);
        Ok(json_ok())
    }

    /// Puts `def` in the place of the first column definition, and folds the text again.
    fn replace_column_def(&mut self, section_idx: usize, def: ColumnDef) {
        let width_before = self.body_wrap_width(section_idx);
        let paragraphs = &mut self.document.sections[section_idx].paragraphs;
        let old = paragraphs
            .iter_mut()
            .flat_map(|para| para.controls.iter_mut())
            .find_map(|control| match control {
                Control::ColumnDef(old) => Some(old),
                _ => None,
            });
        match old {
            Some(old) => *old = def,
            None => {
                if let Some(first) = paragraphs.first_mut() {
                    first.controls.push(Control::ColumnDef(def));
                }
            }
        }
        let folds = self.body_wrap_width(section_idx) != width_before;
        if folds {
            self.reflow_body_paragraphs_in_section(section_idx);
        }
        self.document.sections[section_idx].raw_stream = None;
        self.rebuild_section(section_idx);
        if folds {
            self.reflow_body_footnotes(section_idx);
        }
    }

    /// The sections that need `fit_columns` after their next layout. The first layout of a document keeps the
    /// lines of its file. After an edit, or if the file has no lines, a paragraph can be in a column of another width.
    /// The edit can also be one before the save of this file.
    pub(crate) fn sections_to_fit(&self) -> Vec<usize> {
        if self.first_layout_waits() {
            return Vec::new();
        }
        let differ = |para: &Paragraph| {
            para.controls.iter().any(|control| {
                matches!(control, Control::ColumnDef(def) if def.column_count > 1
                    && (!def.same_width || def.column_type != ColumnType::Normal))
            })
        };
        (self.document.sections.iter().enumerate())
            .filter(|(index, section)| {
                let edited = self.dirty_sections.get(*index) == Some(&true)
                    && (self.pagination.get(*index)).is_some_and(|result| !result.pages.is_empty());
                section.paragraphs.iter().any(differ)
                    && (edited
                        || section.opened_after_edit()
                        || !section.paragraphs.iter().any(has_saved_lines))
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Call this before the layout of `sections_to_fit`. The layout then folds each line at the width of its column.
    pub(crate) fn prepare_columns(&mut self, sections: &[usize]) {
        self.column_widths.clear();
        self.own_columns.clear();
        for &section_idx in sections {
            let section = &self.document.sections[section_idx];
            let page = &section.section_def.page_def;
            let controls = section.paragraphs.iter().flat_map(|para| &para.controls);
            let definitions: Vec<&ColumnDef> = (controls.filter_map(|control| match control {
                Control::ColumnDef(def) => Some(def),
                _ => None,
            }))
            .collect();
            // Other columns can come below these ones. Then the lines of the file decide where each column ends.
            if definitions.len() > 1 && section.paragraphs.iter().any(has_saved_lines) {
                continue;
            }
            let areas = (definitions.iter().filter(|def| def.column_count > 1))
                .flat_map(|def| PageLayoutInfo::from_page_def(page, def, self.dpi).column_areas);
            let widths = ColumnWidths::new(areas.map(|area| area.width));
            let only = matches!(definitions[..], [def] if def.column_type != ColumnType::Normal);
            if widths.is_none() && !only {
                continue;
            }
            let bands = only
                && definitions[0].column_type == ColumnType::Distribute
                && (section.paragraphs.iter().skip(1))
                    .any(|para| para.column_type == ColumnBreakType::Column);
            self.own_columns.insert(section_idx, bands);
            if widths.is_none() && !bands {
                continue;
            }
            if let Some(widths) = widths {
                self.column_widths.insert(section_idx, Arc::new(widths));
            }
            if count_places_through_columns(&mut self.document.sections[section_idx].paragraphs) {
                self.document.sections[section_idx].raw_stream = None;
                self.recompose_section(section_idx);
            }
        }
    }

    /// Gives each line the width of its column, and each column of the last page the same height. The section has
    /// new pages, which `prepare_columns` prepared.
    pub(crate) fn fit_columns(&mut self, section_idx: usize) {
        self.fit_lines_to_columns(section_idx);
        self.balance_columns(section_idx);
    }

    /// Lays out the last page again, for another height of its columns.
    fn lay_out_last_page(&mut self, section_idx: usize, first: usize) {
        self.mark_composed_paragraph_dirty(section_idx, first, true);
        let Ok(()) = self.paginate_with_storage(&crate::storage::Unbounded);
        self.fit_lines_to_columns(section_idx);
    }

    /// The last page, if it has balanced columns.
    fn page_to_balance(&self, section_idx: usize) -> Option<PageToBalance> {
        // The layout balances the bands itself.
        if self.own_columns.get(&section_idx) == Some(&true) {
            return None;
        }
        let paragraphs = &self.document.sections.get(section_idx)?.paragraphs;
        let mut definitions = paragraphs
            .iter()
            .flat_map(|para| &para.controls)
            .filter_map(|control| match control {
                Control::ColumnDef(def) => Some(def),
                _ => None,
            });
        // A section with several definitions can have other columns below the balanced ones.
        let def = definitions
            .next()
            .filter(|_| definitions.next().is_none())?;
        if def.column_type != ColumnType::Distribute || def.column_count < 2 {
            return None;
        }
        let pages = &self.pagination.get(section_idx)?.pages;
        let page = pages.last()?;
        let mut columns = vec![(0.0, 0.0); usize::from(def.column_count)];
        let (mut line, mut first) = (f64::INFINITY, usize::MAX);
        for column in &page.column_contents {
            if column.zone_y_offset != 0.0 {
                return None;
            }
            let index = usize::from(column.column_index);
            let width = page.layout.column_areas.get(index)?.width;
            *columns.get_mut(index)? = (width, column.used_height);
            for item in &column.items {
                first = first.min(item.para_index());
                let (PageItem::FullParagraph { para_index }
                | PageItem::PartialParagraph { para_index, .. }) = item
                else {
                    continue;
                };
                let para = paragraphs.get(*para_index)?;
                if para.column_type == ColumnBreakType::Column {
                    return None;
                }
                for height in para
                    .line_segs
                    .iter()
                    .map(|line| line.line_height + line.line_spacing)
                {
                    line = line.min(hwpunit_to_px(height.max(1), self.dpi));
                }
            }
        }
        line.is_finite().then_some(PageToBalance {
            page: pages.len() - 1,
            first,
            columns,
            line,
        })
    }

    /// Hancom's program gives the columns of the last page the same height, if their kind is `배분 단`. The last
    /// column can be some lines shorter.
    fn balance_columns(&mut self, section_idx: usize) {
        let Some(mut full) = self.page_to_balance(section_idx) else {
            return;
        };
        if self.balanced_pages.remove(&section_idx).is_some() {
            // The height is from before the edit.
            self.lay_out_last_page(section_idx, full.first);
            match self.page_to_balance(section_idx) {
                Some(now) => full = now,
                None => return,
            }
        }
        let most = full.columns.iter().map(|(_, height)| *height);
        let most = most.fold(0.0, f64::max);
        // Text has more lines in a narrow column than in a wide one, but the lines have the same area.
        let area: f64 = full
            .columns
            .iter()
            .map(|(width, height)| width * height)
            .sum();
        let width: f64 = full.columns.iter().map(|(width, _)| width).sum();
        let mut height = (area / width - full.line).max(full.line);
        while height < most {
            self.balanced_pages.insert(section_idx, (full.page, height));
            self.lay_out_last_page(section_idx, full.first);
            let balanced = self.page_to_balance(section_idx).is_some_and(|now| {
                let (last, others) = now.columns.split_last().expect("two columns or more");
                let highest = others.iter().map(|(_, height)| *height);
                now.page == full.page && last.1 <= highest.fold(0.0, f64::max) + 0.1
            });
            if balanced {
                return;
            }
            height += full.line;
        }
        self.balanced_pages.remove(&section_idx);
        self.lay_out_last_page(section_idx, full.first);
    }

    /// The columns of each paragraph, from the pages.
    fn columns_of_paragraphs(&self, section_idx: usize) -> Vec<Vec<Piece>> {
        let mut pieces = vec![Vec::new(); self.document.sections[section_idx].paragraphs.len()];
        for page in &self.pagination[section_idx].pages {
            for column in &page.column_contents {
                let layout = column.zone_layout.as_ref().unwrap_or(&page.layout);
                let Some(area) = layout.column_areas.get(usize::from(column.column_index)) else {
                    continue;
                };
                for item in &column.items {
                    let (para, end) = match item {
                        PageItem::FullParagraph { para_index } => (*para_index, usize::MAX),
                        PageItem::PartialParagraph {
                            para_index,
                            end_line,
                            ..
                        } => (*para_index, *end_line),
                        _ => continue,
                    };
                    let Some(pieces): Option<&mut Vec<Piece>> = pieces.get_mut(para) else {
                        continue;
                    };
                    match pieces.last_mut() {
                        Some(last) if (last.width - area.width).abs() <= 0.1 => last.end = end,
                        _ => pieces.push(Piece {
                            width: area.width,
                            end,
                        }),
                    }
                }
            }
        }
        pieces
    }

    /// Gives the paragraphs the lines that the layout made for their columns. Then the layout runs again, because some
    /// of its rules read the paragraphs of the document. Thus it needs two rounds in most cases.
    fn fit_lines_to_columns(&mut self, section_idx: usize) {
        let Some(widths) = self.column_widths.get(&section_idx).cloned() else {
            return;
        };
        let (mut place, mut rounds_here) = (0, 0);
        let mut narrow = std::collections::HashSet::new();
        for round in 0..MOST_ROUNDS {
            let styles = self.edit_styles();
            let dpi = self.dpi;
            let mut changed = Vec::new();
            for (index, pieces) in self.columns_of_paragraphs(section_idx).iter().enumerate() {
                if narrow.contains(&index) {
                    continue;
                }
                let para = &mut self.document.sections[section_idx].paragraphs[index];
                let (mut start, mut folded) = (0, false);
                for piece in pieces {
                    let lines = start..piece.end;
                    if (widths.first_wrong_line(para, lines, piece.width, &styles, dpi)).is_some() {
                        let first = changed.is_empty() && !folded;
                        folded = true;
                        if first {
                            rounds_here = if index == place { rounds_here + 1 } else { 0 };
                            place = index;
                            if rounds_here >= SAME_PLACE_ROUNDS || round + 1 == MOST_ROUNDS {
                                // The paragraph goes from column to column. Lines of the narrow column are in no
                                // other column.
                                narrow.insert(index);
                                ColumnWidths::fold(para, 0, widths.least(), &styles, dpi);
                                break;
                            }
                        }
                        if !ColumnWidths::fold(para, start, piece.width, &styles, dpi) {
                            ColumnWidths::fold(para, 0, piece.width, &styles, dpi);
                        }
                    }
                    start = piece.end;
                }
                if folded {
                    changed.push(index);
                }
            }
            if changed.is_empty() {
                return;
            }
            self.document.sections[section_idx].raw_stream = None;
            for index in changed {
                self.fit_cell_grid(section_idx, index, &styles);
                self.recompose_paragraph(section_idx, index);
            }
            let Ok(()) = self.paginate_with_storage(&crate::storage::Unbounded);
        }
    }
}
