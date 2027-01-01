//! The place of a table in HTML, from a copy in one document to a paste in another document.
//!
//! CSS has no words for it: if the table is a letter of its line, how the text goes around it, from where its place
//! counts, and if it divides at the end of a page. The copy writes these values in an attribute of the tag `table`.
//! Other programs ignore this attribute.

use super::helpers::html_quoted_attribute;
use crate::model::table::{Table, TablePageBreak};

const ATTRIBUTE: &str = "data-hwp-table-place";

/// The values of the place. They have the units and the bits of the object record of HWP.
pub(crate) struct TablePlace {
    pub(crate) flags: u32,
    pub(crate) vertical_offset: u32,
    pub(crate) horizontal_offset: u32,
    /// Left, right, top and bottom.
    pub(crate) margins: [i16; 4],
    pub(crate) page_break: TablePageBreak,
}

impl TablePlace {
    /// A table of another program in a cell is a letter of the line of the cell.
    const NEW_IN_CELL: TablePlace = TablePlace {
        flags: 0x082A_2311,
        vertical_offset: 0,
        horizontal_offset: 0,
        margins: [283; 4],
        page_break: TablePageBreak::None,
    };

    /// A table of another program in the text of a page is between the lines, as a new table of the editor. A table in a line
    /// does not divide, and no page shows its rows below the end of the page.
    const NEW_IN_BODY: TablePlace = TablePlace {
        flags: Self::NEW_IN_CELL.flags & !1,
        page_break: TablePageBreak::RowBreak,
        ..Self::NEW_IN_CELL
    };

    /// The place in the tag `table`, or the place of a new table if the tag comes from another program.
    pub(crate) fn of_tag(tag: &str, in_body: bool) -> TablePlace {
        Self::read(tag).unwrap_or(if in_body {
            Self::NEW_IN_BODY
        } else {
            Self::NEW_IN_CELL
        })
    }

    fn read(tag: &str) -> Option<TablePlace> {
        let mut values = html_quoted_attribute(tag, ATTRIBUTE)?.split(' ');
        let mut next = || values.next()?.parse::<i64>().ok();
        let place = TablePlace {
            flags: u32::try_from(next()?).ok()?,
            vertical_offset: u32::try_from(next()?).ok()?,
            horizontal_offset: u32::try_from(next()?).ok()?,
            margins: [
                i16::try_from(next()?).ok()?,
                i16::try_from(next()?).ok()?,
                i16::try_from(next()?).ok()?,
                i16::try_from(next()?).ok()?,
            ],
            page_break: match next()? {
                0 => TablePageBreak::None,
                1 => TablePageBreak::CellBreak,
                2 => TablePageBreak::RowBreak,
                _ => return None,
            },
        };
        Some(place)
    }

    /// The attribute for the tag `table` of a copy.
    pub(crate) fn attribute(table: &Table) -> String {
        let common = &table.common;
        let page_break = match table.page_break {
            TablePageBreak::None => 0,
            TablePageBreak::CellBreak => 1,
            TablePageBreak::RowBreak => 2,
        };
        format!(
            "{ATTRIBUTE}=\"{} {} {} {} {} {} {} {page_break}\"",
            crate::serializer::control::pack_common_attr_bits(common),
            common.vertical_offset,
            common.horizontal_offset,
            table.outer_margin_left,
            table.outer_margin_right,
            table.outer_margin_top,
            table.outer_margin_bottom,
        )
    }
}
