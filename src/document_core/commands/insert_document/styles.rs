//! The formats of the new part: with its own styles, or with the styles of this document.

use std::collections::{BTreeSet, HashMap};

use super::{invalid, Keep};
use crate::document_core::commands::foreign_paste::{
    build_table_index, find_or_push, ForeignIdMap,
};
use crate::error::HwpError;
use crate::model::document::{DocInfo, Document, Section};
use crate::model::identity::walk::{walk, Node};
use crate::model::style::{
    BorderFill, BorderLine, BorderLineType, Bullet, CharShape, DiagonalLine, Fill, HeadType,
    NumberingHead, ParaShape, SolidFill, Style,
};

/// A background without a color.
const NO_COLOR: u32 = u32::MAX;
/// A paragraph has one byte for the number of its style.
const MAX_STYLES: usize = 256;

/// The numberings that must start with their own first number: those of the lists, and those of the headings in the
/// sections from `first_kept` on. The first numbering is 1.
pub(super) fn own_numberings(
    sections: &mut [Section],
    part: &Document,
    first_kept: usize,
) -> Result<BTreeSet<u16>, HwpError> {
    let shapes = &part.doc_info.para_shapes;
    let mut found: BTreeSet<u16> = sections[first_kept..]
        .iter()
        .map(|section| section.section_def.outline_numbering_id)
        .collect();
    for section in sections {
        walk(&mut section.paragraphs, |node| {
            if let Node::Paragraph(paragraph) = node {
                let shape = shapes.get(usize::from(paragraph.para_shape_id));
                found.extend(
                    shape
                        .filter(|shape| shape.head_type == HeadType::Number)
                        .map(|shape| shape.numbering_id),
                );
            }
            Ok(())
        })?;
    }
    found.remove(&0);
    Ok(found)
}

/// Gives each style of the part its style in this document: the one with the same name, or a new one. With `own_look`,
/// a style with the same name and another look becomes a copy, as in Hancom's program.
///
/// Returns the styles that have no place here. Their text has the first style, and keeps its look.
pub(super) fn take_styles(
    info: &mut DocInfo,
    styles: &[Style],
    map: &mut ForeignIdMap,
    own_look: bool,
) -> BTreeSet<u8> {
    let before = info.styles.len();
    let mut lost = BTreeSet::new();
    for (old, style) in styles.iter().enumerate() {
        let mut new = Style {
            raw_data: None,
            para_shape_id: map.para_shape(style.para_shape_id),
            char_shape_id: u16::try_from(map.char_shape(u32::from(style.char_shape_id)))
                .unwrap_or(0),
            ..style.clone()
        };
        let same_name = info
            .styles
            .iter()
            .position(|own| own.local_name == new.local_name && own.style_type == new.style_type);
        let index = match same_name {
            Some(index) if !own_look || same_look(info, &info.styles[index], &new) => index,
            _ if info.styles.len() >= MAX_STYLES => {
                lost.extend(u8::try_from(old));
                0
            }
            _ => {
                if same_name.is_some() {
                    name_copy(&info.styles, &mut new);
                }
                info.styles.push(new);
                info.styles.len() - 1
            }
        };
        map.styles.push(u8::try_from(index).unwrap_or(0));
    }
    for style in &mut info.styles[before.min(MAX_STYLES)..] {
        style.next_style_id = map.style(style.next_style_id);
    }
    lost
}

/// The names that Hancom's program gives to a copy.
fn name_copy(styles: &[Style], new: &mut Style) {
    let (local, english) = (new.local_name.clone(), new.english_name.clone());
    for number in 1..=MAX_STYLES {
        new.local_name = format!("{local} 사본{number}");
        if !english.is_empty() {
            new.english_name = format!("{english} Copy{number}");
        }
        if !styles.iter().any(|own| own.local_name == new.local_name) {
            break;
        }
    }
}

/// A person sees no difference between the styles.
///
/// A HWP file and a HWPX file have different bits and numbers for the same look. And a list of the part has its own
/// numbering, also if the numbering is the same. So this compares what the numbers stand for.
fn same_look(info: &DocInfo, own: &Style, new: &Style) -> bool {
    same_paragraph(info, own.para_shape_id, new.para_shape_id)
        && same_letters(info, own.char_shape_id.into(), new.char_shape_id.into())
}

fn same_letters(info: &DocInfo, a: u32, b: u32) -> bool {
    let shape = |id: u32| info.char_shapes.get(id as usize);
    let (Some(a), Some(b)) = (shape(a), shape(b)) else {
        return false;
    };
    let with_border_of_b = CharShape {
        border_fill_id: b.border_fill_id,
        ..a.clone()
    };
    with_border_of_b == *b && border(info, a.border_fill_id) == border(info, b.border_fill_id)
}

fn same_paragraph(info: &DocInfo, a: u16, b: u16) -> bool {
    let shape = |id: u16| info.para_shapes.get(usize::from(id));
    let (Some(a), Some(b)) = (shape(a), shape(b)) else {
        return false;
    };
    // The alignment and the head have their own fields. Only a HWP file has them in the bits too.
    const BITS: u32 = (0x7 << 2) | (0x1F << 23);
    let plain = |shape: &ParaShape| ParaShape {
        attr1: shape.attr1 & !BITS,
        tab_def_id: 0,
        numbering_id: 0,
        border_fill_id: 0,
        break_latin_word: None,
        ..shape.clone()
    };
    let tabs = |shape: &ParaShape| info.tab_defs.get(usize::from(shape.tab_def_id));
    plain(a) == plain(b)
        && tabs(a) == tabs(b)
        && border(info, a.border_fill_id) == border(info, b.border_fill_id)
        && same_head(info, a, b)
}

/// The sign before the text of a list. The headings have the numbering of their section.
fn same_head(info: &DocInfo, a: &ParaShape, b: &ParaShape) -> bool {
    let index = |shape: &ParaShape| usize::from(shape.numbering_id).checked_sub(1);
    match a.head_type {
        HeadType::None | HeadType::Outline => true,
        HeadType::Number => {
            let numbering = |shape| info.numberings.get(index(shape)?);
            let (Some(a), Some(b)) = (numbering(a), numbering(b)) else {
                return index(a) == index(b);
            };
            let plain = |head: &NumberingHead| {
                let NumberingHead {
                    attr,
                    width_adjust,
                    text_distance,
                    number_format,
                    ..
                } = *head;
                (attr, width_adjust, text_distance, number_format)
            };
            a.level_formats == b.level_formats
                && a.start_number == b.start_number
                && a.level_start_numbers == b.level_start_numbers
                && (a.heads.iter().zip(&b.heads)).all(|(a, b)| {
                    plain(a) == plain(b)
                        && (a.char_shape_id == b.char_shape_id
                            || same_letters(info, a.char_shape_id, b.char_shape_id))
                })
        }
        HeadType::Bullet => {
            let bullet = |shape| info.bullets.get(index(shape)?);
            let (Some(a), Some(b)) = (bullet(a), bullet(b)) else {
                return index(a) == index(b);
            };
            let plain = |bullet: &Bullet| {
                (
                    (bullet.bullet_char, bullet.check_bullet_char),
                    (bullet.width_adjust, bullet.text_distance),
                    (bullet.image_reference(), bullet.image_data),
                )
            };
            plain(a) == plain(b)
                && (a.char_shape_id == b.char_shape_id
                    || same_letters(info, a.char_shape_id, b.char_shape_id))
        }
    }
}

/// What a person sees of a border and a background. `None`: nothing.
fn border(info: &DocInfo, id: u16) -> Option<BorderFill> {
    let mut look = info
        .border_fills
        .get(usize::from(id).checked_sub(1)?)?
        .clone();
    look.raw_data = None;
    for line in &mut look.borders {
        if line.line_type == BorderLineType::None {
            *line = BorderLine::default();
        }
    }
    let no_color = |fill: &SolidFill| {
        fill.background_color == NO_COLOR && !(0..=5).contains(&fill.pattern_type)
    };
    look.fill.solid = look.fill.solid.filter(|fill| !no_color(fill));
    let fill = &look.fill;
    if fill.solid.is_none() && fill.gradient.is_none() && fill.image.is_none() {
        look.fill = Fill::default();
    }
    if look.attr == 0 {
        // The line across the cell is not in use.
        look.diagonal = DiagonalLine::default();
    }
    let nothing = BorderFill {
        three_d: look.three_d,
        ..BorderFill::default()
    };
    (look != nothing).then_some(look)
}

/// Gives the text of the part the formats of the styles in this document. What a text has in another way than its own
/// style stays.
///
/// `caret` is the letter shape at the caret, if the first line goes into a paragraph with text. Returns the letter
/// shapes of this line.
pub(super) fn follow_styles(
    info: &mut DocInfo,
    styles: &[Style],
    sections: &mut [Section],
    lost: &BTreeSet<u8>,
    keep: Keep,
    caret: Option<u32>,
    map: &mut ForeignIdMap,
) -> Result<Vec<u32>, HwpError> {
    let mut letters = Shapes::new(std::mem::take(&mut info.char_shapes));
    let mut paragraphs = Shapes::new(std::mem::take(&mut info.para_shapes));
    // The other document has the numbers of its own. These have the numbers of this one.
    let own_style = |style: u8| info.styles.get(usize::from(map.styles[usize::from(style)]));
    for section in sections.iter_mut() {
        walk(&mut section.paragraphs, |node| {
            let Node::Paragraph(paragraph) = node else {
                return Ok(());
            };
            let id = paragraph.style_id;
            let Some(style) = styles.get(usize::from(id)).filter(|_| !lost.contains(&id)) else {
                return Ok(());
            };
            let own = own_style(id).ok_or_else(|| invalid("There is no style"))?;
            let old = paragraph.para_shape_id;
            map.paragraphs_of_style.entry((id, old)).or_insert_with(|| {
                let from = map_id(&map.para_shapes, style.para_shape_id);
                let with = map_id(&map.para_shapes, old);
                u16::try_from(paragraphs.follow(own.para_shape_id.into(), from, with)).unwrap_or(0)
            });
            if keep == Keep::Nothing {
                for shape in &paragraph.char_shapes {
                    let old = shape.char_shape_id;
                    map.letters_of_style.entry((id, old)).or_insert_with(|| {
                        let from = map_id(&map.char_shapes, style.char_shape_id);
                        let with = map_id(&map.char_shapes, old);
                        letters.follow(own.char_shape_id.into(), from, with)
                    });
                }
            }
            Ok(())
        })?;
    }
    let first = sections
        .first()
        .and_then(|section| section.paragraphs.first());
    let line = match (first, caret) {
        (Some(first), Some(caret)) if keep == Keep::Nothing => {
            let style = styles.get(usize::from(first.style_id));
            let shape_of = |id: u32| map_id(&map.char_shapes, id);
            let from = style.map_or(caret, |style| shape_of(style.char_shape_id.into()));
            (first.char_shapes.iter())
                .map(|shape| letters.follow(caret, from, shape_of(shape.char_shape_id)))
                .collect()
        }
        _ => Vec::new(),
    };
    info.char_shapes = letters.all;
    info.para_shapes = paragraphs.all;
    Ok(line)
}

/// The number in this document of a shape of the part.
fn map_id<I: Into<u32>, N: Copy + Into<u32>>(numbers: &[N], old: I) -> u32 {
    let old = old.into();
    numbers.get(old as usize).map_or(old, |new| (*new).into())
}

/// The letter shapes or the paragraph shapes of a document.
struct Shapes<T> {
    all: Vec<T>,
    index: HashMap<String, usize>,
}

impl<T: Follow> Shapes<T> {
    fn new(all: Vec<T>) -> Self {
        Self {
            index: build_table_index(&all),
            all,
        }
    }

    /// The shape `own`, with each value that `with` has in another way than `from`.
    fn follow(&mut self, own: u32, from: u32, with: u32) -> u32 {
        let get = |id: u32| self.all.get(id as usize);
        let (Some(a), Some(b), Some(c)) = (get(own), get(from), get(with)) else {
            return with;
        };
        if a == b {
            return with;
        }
        if b == c {
            return own;
        }
        let new = a.followed(b, c);
        u32::try_from(find_or_push(&mut self.all, &mut self.index, new)).unwrap_or(with)
    }
}

trait Follow: Clone + PartialEq + serde::Serialize {
    fn followed(&self, from: &Self, with: &Self) -> Self;
}

/// Takes the fields of `with` that are not the same in `from`.
macro_rules! take_fields {
    ($new:ident, $from:ident, $with:ident: $($field:ident),+ $(,)?) => {
        $(if $with.$field != $from.$field {
            $new.$field = $with.$field.clone();
        })+
    };
}

/// The same for each script of a letter shape.
macro_rules! take_scripts {
    ($new:ident, $from:ident, $with:ident: $($field:ident),+ $(,)?) => {
        $(for script in 0..$new.$field.len() {
            if $with.$field[script] != $from.$field[script] {
                $new.$field[script] = $with.$field[script];
            }
        })+
    };
}

/// The same for the values in the bits of a number. The bits of a mask in `groups` are one value.
fn take_bits(new: &mut u32, from: u32, with: u32, groups: &[u32]) {
    let mut single = u32::MAX;
    for group in groups {
        single &= !group;
        if (from ^ with) & group != 0 {
            *new = (*new & !group) | (with & group);
        }
    }
    let changed = (from ^ with) & single;
    *new = (*new & !changed) | (with & changed);
}

impl Follow for CharShape {
    fn followed(&self, from: &Self, with: &Self) -> Self {
        // The underline, its shape, the outline, the shadow, the scripts, the emphasis and the strikethrough.
        const GROUPS: [u32; 7] = [
            0x3 << 2,
            0xF << 4,
            0x7 << 8,
            0x3 << 11,
            0x7 << 18,
            0xF << 21,
            0xF << 26,
        ];
        let mut new = self.clone();
        new.raw_data = None;
        take_scripts!(new, from, with: font_ids, ratios, spacings, relative_sizes, char_offsets);
        take_fields!(new, from, with:
            text_paint, base_size, italic, bold, underline_type, outline_type, shadow_type, shadow_offset_x,
            shadow_offset_y, text_color, underline_color, shade_color, shadow_color, border_fill_id, strike_color,
            strikethrough, subscript, superscript, emboss, engrave, emphasis_dot, underline_shape, strike_shape,
            kerning, use_font_space,
        );
        take_bits(&mut new.attr, from.attr, with.attr, &GROUPS);
        new
    }
}

impl Follow for ParaShape {
    fn followed(&self, from: &Self, with: &Self) -> Self {
        // The kind of the line spacing, the alignment, the line breaks, the minimum space, the vertical alignment, and
        // the kind and the level of the number.
        const SPACING: u32 = 0x3;
        const HEAD: u32 = 0x1F << 23;
        const GROUPS: [u32; 6] = [SPACING, 0x7 << 2, 0x3 << 5, 0x7F << 9, 0x3 << 20, HEAD];
        let mut new = self.clone();
        new.raw_data = None;
        take_fields!(new, from, with:
            margin_left, margin_right, indent, spacing_before, spacing_after, alignment, tab_def_id, break_latin_word,
        );
        take_bits(&mut new.attr1, from.attr1, with.attr1, &GROUPS);
        take_bits(&mut new.attr2, from.attr2, with.attr2, &[0x3]);
        if (from.border_fill_id, from.border_spacing) != (with.border_fill_id, with.border_spacing)
        {
            new.border_fill_id = with.border_fill_id;
            new.border_spacing = with.border_spacing;
        }
        // A value without its kind has another meaning.
        let spacing = |shape: &Self| {
            (
                shape.line_spacing,
                shape.line_spacing_type,
                shape.line_spacing_v2,
                shape.attr3,
            )
        };
        if spacing(from) != spacing(with) {
            new.line_spacing = with.line_spacing;
            new.line_spacing_type = with.line_spacing_type;
            new.line_spacing_v2 = with.line_spacing_v2;
            new.attr3 = with.attr3;
            new.attr1 = (new.attr1 & !SPACING) | (with.attr1 & SPACING);
        }
        let head = |shape: &Self| (shape.head_type, shape.para_level, shape.numbering_id);
        if head(from) != head(with) {
            new.head_type = with.head_type;
            new.para_level = with.para_level;
            new.numbering_id = with.numbering_id;
            new.attr1 = (new.attr1 & !HEAD) | (with.attr1 & HEAD);
        }
        new.hwpx_default_horizontal_margins = None;
        new
    }
}
