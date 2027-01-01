//! Creates and updates a table of contents, in the form that Hancom's program writes.
//!
//! A table of contents is one field over several paragraphs: a title, one line for each heading, then a blank
//! paragraph, a title and the lines for each other list. The first paragraph has the start of the field, the last one
//! its end. Each line has the text, a tab and the page number.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::Range;

use crate::document_core::queries::bookmark_query::{field_spans, orphan_end_of, BookmarkPlace};
use crate::document_core::queries::contents_targets::{ContentsTarget, HeadingFilter, TargetKind};
use crate::document_core::DocumentCore;
use crate::error::HwpError;
use crate::model::contents_field::{
    contents_field, contents_link, make, object_link_command, ContentsCommand, LinkKind,
    DEFAULT_LEADER,
};
use crate::model::control::{Control, FieldType, Parameter};
use crate::model::document::Document;
use crate::model::event::DocumentEvent;
use crate::model::hyperlink::command_object_id;
use crate::model::paragraph::{
    CharShapeRef, FieldRange, OrphanFieldEnd, Paragraph, TAB_EXT_PLACEHOLDER,
};
use crate::model::style::{CharShapeMods, HeadType, ParaShapeMods, TabItem, UnderlineType};
use crate::parser::tags;

/// The colour of a link. A colour has the order blue, green, red.
const LINK_COLOR: u32 = 0x00FF_0000;
/// Hancom's program has styles for three levels. A deeper level uses the last one.
const LEVELS_WITH_STYLE: u8 = 3;
/// New lines move the pages, and new page numbers can move them again.
const MAX_PASSES: usize = 6;
/// Above this number of cells, the comparison of the old and the new lines does not start.
const MAX_COMPARISONS: usize = 16_000_000;

/// What a new table of contents collects, and how it shows it.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct ContentsOptions {
    pub headings: bool,
    /// Collect the paragraphs with an outline level.
    pub outline: bool,
    /// The number of outline levels, 1 to 10.
    pub levels: u8,
    /// Collect the paragraphs with these styles.
    pub styles: Vec<String>,
    /// Collect the paragraphs with the code "show in the table of contents".
    pub title_marks: bool,
    pub tables: bool,
    pub pictures: bool,
    pub equations: bool,
    /// The line between the text and the page number: the same numbers as for a tab, 0 for none.
    pub leader: u8,
    /// Put the page number at the right edge with the automatic tab. It has no leader line.
    pub auto_tab_right: bool,
    pub links: bool,
    /// Put a title above each list.
    pub titles: bool,
}

impl Default for ContentsOptions {
    fn default() -> Self {
        Self {
            headings: true,
            outline: true,
            levels: 3,
            styles: Vec::new(),
            title_marks: false,
            tables: false,
            pictures: false,
            equations: false,
            leader: DEFAULT_LEADER,
            auto_tab_right: false,
            links: true,
            titles: true,
        }
    }
}

/// A table of contents in the document.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentsInfo {
    pub field_id: u32,
    /// The first paragraph.
    pub place: BookmarkPlace,
    /// The last paragraph, in the same list of paragraphs.
    pub end_para: usize,
    /// False if the command of the field has a form that this engine does not know. Then it cannot update it.
    pub can_update: bool,
    pub headings: bool,
    pub outline: bool,
    pub levels: u8,
    pub styles: Vec<String>,
    pub title_marks: bool,
    pub tables: bool,
    pub pictures: bool,
    pub equations: bool,
    pub leader: u8,
    pub auto_tab_right: bool,
    pub links: bool,
}

/// What a create or an update did.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentsReport {
    pub ok: bool,
    /// Why nothing changed: `noTargets`, `insideField`, `notFound` or `unknownFormat`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    pub field_id: u32,
    pub section: usize,
    pub para: usize,
    pub end_para: usize,
    /// The number of lines with a page number.
    pub entries: usize,
    /// The lines that are new.
    pub added: Vec<String>,
    /// The lines that are gone, because no heading or caption has their text.
    pub removed: Vec<String>,
    /// The number of lines with another text or page number.
    pub changed: usize,
    /// Headings and captions before the table of contents that an update did not add. The old list had no line for
    /// one there, for example because the author removed the lines of the cover.
    pub skipped: Vec<String>,
}

impl ContentsReport {
    fn refused(reason: &'static str) -> Self {
        Self {
            reason: Some(reason),
            ..Self::default()
        }
    }
}

/// One line of the table of contents that has a page number, in the old text.
struct OldLine {
    para: usize,
    key: String,
    link: Option<u32>,
}

/// A paragraph of the new table of contents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    /// A paragraph of the old one.
    Kept(usize),
    /// A line for this target.
    Line(usize),
    Title(TargetKind),
    Blank,
}

/// The formats of the paragraphs that this engine makes.
struct Formats {
    /// The tab for the page number.
    tab: ParaShapeMods,
    title: (u8, u16, u32),
    blank: (u8, u16, u32),
    /// For each level: style, paragraph format, letter format, letter format of a link.
    lines: Vec<(u8, u16, u32, u32)>,
}

impl DocumentCore {
    /// All tables of contents in the text and in table cells.
    pub fn tables_of_contents_native(&self) -> Vec<ContentsInfo> {
        let mut found = Vec::new();
        for (section, content) in self.document.sections.iter().enumerate() {
            let place = BookmarkPlace {
                section,
                para: 0,
                cell_path: Vec::new(),
                header_footer: None,
            };
            find_contents(&content.paragraphs, &place, &mut found);
        }
        found
    }

    /// Puts a table of contents at a place in the text. `offset` is the place in the paragraph, as for a split of the
    /// paragraph. An empty paragraph becomes a part of it. Text after the place stays below it.
    pub fn create_table_of_contents_native(
        &mut self,
        section: usize,
        para: usize,
        offset: usize,
        options: &ContentsOptions,
    ) -> Result<ContentsReport, HwpError> {
        if !(1..=10).contains(&options.levels) {
            return Err(invalid("the number of levels must be 1 to 10"));
        }
        if options.styles.iter().any(|name| name.contains(';')) {
            return Err(invalid("the name of a style cannot contain a semicolon"));
        }
        let list = &self
            .document
            .sections
            .get(section)
            .ok_or_else(|| invalid("the section does not exist"))?
            .paragraphs;
        // The place can be older than the last edit.
        let paragraph = list
            .get(para)
            .ok_or_else(|| invalid("the paragraph does not exist"))?;
        if offset > paragraph.split_end() {
            return Err(invalid("the place is after the end of the paragraph"));
        }
        let inside_field = field_spans(list)
            .into_iter()
            .any(|(start, end)| start < (para, offset) && (para, offset) < end);
        if inside_field {
            return Ok(ContentsReport::refused("insideField"));
        }
        self.finish_viewport_layout();
        let command = self.contents_command(options);
        let mut targets = self.targets_of(&command);
        if targets.is_empty() {
            return Ok(ContentsReport::refused("noTargets"));
        }
        self.give_ids(&mut targets, command.links);
        let formats = self.contents_formats(&command, section, para);
        let field_id = self.next_click_here_field_id();
        let mut link_id = field_id;

        let mut lines = Vec::new();
        // For each line with a page number: its target and its place in `lines`.
        let mut entries = Vec::new();
        for kind in kinds_of(&command) {
            let some = options.titles || targets.iter().any(|target| target.kind == kind);
            if some && !lines.is_empty() {
                lines.push(plain_paragraph("", formats.blank));
            }
            if options.titles {
                lines.push(plain_paragraph(title_of(kind), formats.title));
            }
            for (index, target) in targets.iter().enumerate() {
                if target.kind == kind {
                    link_id += 1;
                    entries.push((index, lines.len()));
                    lines.push(line_paragraph(target, &formats, command.links, link_id));
                }
            }
        }
        if lines.is_empty() {
            return Ok(ContentsReport::refused("noTargets"));
        }
        open_field(&mut lines[0], &command, field_id);

        let list = &mut self.document.sections[section].paragraphs;
        let mut rest = list[para].split_at(offset);
        let mut first = para + 1;
        if holds_only_settings(&list[para]) {
            // The number that a link names goes with the text.
            if let Some(id) = list[para].instance_id() {
                rest.set_instance_id(id);
                list[para].set_instance_id(0);
            }
            rest.numbering_restart = list[para].numbering_restart.take();
            // The empty paragraph becomes the first line. It keeps the section and the page break.
            first = para;
            let line = lines.remove(0);
            let head = &mut list[para];
            head.para_shape_id = line.para_shape_id;
            head.style_id = line.style_id;
            head.char_shapes = line.char_shapes.first().cloned().into_iter().collect();
            head.merge_from(&line);
            head.invalidate_layout_inputs();
        }
        let end = if rest.has_para_text_content() {
            lines.push(plain_paragraph("", formats.blank));
            let end = lines.len() - 1;
            lines.push(rest);
            end
        } else {
            lines.push(rest);
            lines.len() - 1
        };
        self.clear_heading_format(&mut lines[end], &formats);
        let shape = lines[end].para_shape_id;
        lines[end].para_shape_id = self.document.find_or_create_para_shape(shape, &formats.tab);
        self.take_new_formats();
        close_field(&mut lines[end], field_id);
        let count = lines.len();
        let list = &mut self.document.sections[section].paragraphs;
        list.splice(para + 1..para + 1, lines);
        let end_para = para + 1 + end;

        let place = BookmarkPlace {
            section,
            para: first,
            cell_path: Vec::new(),
            header_footer: None,
        };
        let entries: Vec<(usize, usize)> = entries
            .into_iter()
            .map(|(target, line)| (target, first + line))
            .collect();
        let new = para + 1..para + 1 + count;
        self.settle_paragraphs(&place, para, &[para], Some((para + 1..para + 1, new)));
        self.settle_page_numbers(&command, &place, &entries);
        self.event_log.push(DocumentEvent::ParagraphInserted {
            section,
            para: first,
        });
        Ok(ContentsReport {
            ok: true,
            field_id,
            section,
            para: first,
            end_para,
            entries: entries.len(),
            added: targets.iter().map(ContentsTarget::line).collect(),
            ..ContentsReport::default()
        })
    }

    /// Makes a table of contents correct again. Its place, its format, blank paragraphs and other text of the author
    /// stay. A line changes only if the heading or its page changed.
    pub fn update_table_of_contents_native(
        &mut self,
        field_id: u32,
    ) -> Result<ContentsReport, HwpError> {
        self.finish_viewport_layout();
        let Some(info) = self
            .tables_of_contents_native()
            .into_iter()
            .find(|info| info.field_id == field_id)
        else {
            return Ok(ContentsReport::refused("notFound"));
        };
        let place = info.place.clone();
        let begin = place.cell_path.last().map_or(place.para, |entry| entry.2);
        let list = self.contents_list_mut(&place)?;
        let command = list[begin]
            .controls
            .iter()
            .find_map(|control| match control {
                Control::Field(field)
                    if field.field_type == FieldType::TableOfContents
                        && field.field_id == field_id =>
                {
                    ContentsCommand::parse(&field.command)
                }
                _ => None,
            });
        let Some(command) = command.filter(|_| info.can_update) else {
            return Ok(ContentsReport::refused("unknownFormat"));
        };
        let mut targets = self.targets_of(&command);
        self.give_ids(&mut targets, command.links);

        let list = self.contents_list_mut(&place)?;
        let region = begin..info.end_para + 1;
        let old: Vec<OldLine> = region
            .clone()
            .filter_map(|para| old_line(&list[para], para, field_id))
            .collect();
        let (matches, skipped) = find_lines(&old, &targets, &place);
        let slots = arrange(list, &region, &old, &targets, &matches, &skipped, &command);
        let formats = self.contents_formats(&command, place.section, place.para);

        let mut report = ContentsReport {
            ok: true,
            field_id,
            section: place.section,
            skipped: skipped.iter().map(|index| targets[*index].line()).collect(),
            ..ContentsReport::default()
        };
        // The lines that stay get the new text and the new link.
        let mut touched = HashSet::new();
        let list = self.contents_list_mut(&place)?;
        for (index, target) in targets.iter().enumerate() {
            if let Some(line) = matches[index] {
                let para = old[line].para;
                if rewrite_line(&mut list[para], target) {
                    touched.insert(para);
                }
            }
        }
        let mut next_link = self.next_click_here_field_id();
        let list = self.contents_list_mut(&place)?;
        let kept_lines: HashMap<usize, usize> = old
            .iter()
            .enumerate()
            .filter_map(|(line, old)| {
                let target = matches.iter().position(|found| *found == Some(line))?;
                Some((old.para, target))
            })
            .collect();
        let mut paragraphs: Vec<Option<Paragraph>> =
            list[region.clone()].iter().cloned().map(Some).collect();
        let templates: Vec<(usize, Paragraph)> = kept_lines
            .iter()
            .map(|(para, target)| (*target, list[*para].clone()))
            .collect();
        let mut new = Vec::new();
        let mut entries = Vec::new();
        let mut changed_places = Vec::new();
        for slot in &slots {
            let at = begin + new.len();
            match slot {
                Slot::Kept(para) => {
                    if let Some(target) = kept_lines.get(para) {
                        entries.push((*target, at));
                    }
                    if touched.contains(para) {
                        changed_places.push(at);
                    }
                    new.extend(paragraphs[para - begin].take());
                }
                Slot::Line(target) => {
                    entries.push((*target, at));
                    let line = &targets[*target];
                    report.added.push(line.line());
                    next_link += 1;
                    new.push(match template_for(&templates, &targets, *target) {
                        Some(template) => line_like(template, line, next_link),
                        None => line_paragraph(line, &formats, command.links, next_link),
                    });
                }
                Slot::Title(kind) => new.push(plain_paragraph(title_of(*kind), formats.title)),
                Slot::Blank => new.push(plain_paragraph("", formats.blank)),
            }
        }
        // An old line that must keep its paragraph becomes blank.
        for line in &old {
            if kept_lines.contains_key(&line.para) {
                continue;
            }
            report.removed.push(line_text(&list[line.para]));
            let at = slots.iter().position(|slot| *slot == Slot::Kept(line.para));
            if let Some(at) = at {
                clear_line(&mut new[at]);
                changed_places.push(begin + at);
            }
        }
        report.entries = entries.len();
        report.para = begin;

        let same_paragraphs = slots.len() == region.len()
            && slots
                .iter()
                .zip(region.clone())
                .all(|(slot, para)| *slot == Slot::Kept(para));
        move_field_end(&mut new, field_id);
        report.end_para = begin + new.len() - 1;
        let count = new.len();
        list.splice(region.clone(), new);
        if !same_paragraphs {
            let first = begin.saturating_sub(1);
            self.settle_paragraphs(&place, first, &[], Some((region, begin..begin + count)));
        } else if !changed_places.is_empty() {
            self.settle_paragraphs(&place, begin, &changed_places, None);
        } else {
            self.paginate_if_needed();
        }
        let old_place = |at: usize| match slots[at - begin] {
            Slot::Kept(para) => Some(para),
            _ => None,
        };
        let pages = self.settle_page_numbers(&command, &place, &entries);
        touched.extend(pages.into_iter().filter_map(old_place));
        report.changed = touched.len();
        Ok(report)
    }

    /// The command that the dialog of Hancom's program writes for these options.
    fn contents_command(&self, options: &ContentsOptions) -> ContentsCommand {
        let mut bits = 0;
        let mut add = |on: bool, bit: u32| bits |= if on { bit } else { 0 };
        let by_style = options.headings && !options.styles.is_empty();
        add(options.headings, make::HEADINGS);
        add(options.tables, make::TABLES);
        add(options.pictures, make::PICTURES);
        add(options.equations, make::EQUATIONS);
        add(options.headings && options.outline, make::BY_OUTLINE);
        add(by_style, make::BY_STYLE);
        add(options.headings && options.title_marks, make::BY_TITLE_MARK);
        let mut styles = Vec::new();
        if by_style {
            // With both, Hancom's program puts the styles of the outline levels first.
            if options.outline {
                styles.extend(
                    (1..=options.levels)
                        .map(|level| format!("개요 {level}"))
                        .filter(|name| self.style_named(name).is_some()),
                );
            }
            for name in &options.styles {
                if !styles.contains(name) {
                    styles.push(name.clone());
                }
            }
        }
        ContentsCommand {
            make: bits,
            styles,
            levels: options.levels,
            auto_tab_right: options.auto_tab_right,
            leader: options.leader,
            links: options.links,
        }
    }

    fn style_named(&self, name: &str) -> Option<u8> {
        let index = self
            .document
            .doc_info
            .styles
            .iter()
            .position(|style| style.style_type == 0 && style.local_name == name)?;
        u8::try_from(index).ok()
    }

    /// The targets in the order of the lines: headings, tables, pictures, equations.
    fn targets_of(&self, command: &ContentsCommand) -> Vec<ContentsTarget> {
        let by_style = command.has(make::BY_STYLE);
        let by_mark = command.has(make::BY_TITLE_MARK);
        let by_outline = command.has(make::BY_OUTLINE) || !(by_style || by_mark);
        let headings = command.has(make::HEADINGS);
        let filter = HeadingFilter {
            outline_levels: if headings && by_outline {
                command.levels
            } else {
                0
            },
            styles: if headings && by_style {
                command
                    .styles
                    .iter()
                    .filter_map(|name| self.style_named(name))
                    .collect()
            } else {
                Vec::new()
            },
            title_marks: headings && by_mark,
        };
        let kinds = kinds_of(command);
        let mut targets = self.contents_targets(&filter);
        targets.retain(|target| kinds.contains(&target.kind));
        targets.sort_by_key(|target| target.kind);
        targets
    }

    /// Gives a number to each heading and object that a link must name and that has none of its own.
    pub(crate) fn give_ids(&mut self, targets: &mut [ContentsTarget], links: bool) {
        if !links {
            return;
        }
        use crate::model::identity::walk::{walk_ref, RefNode};
        // The first paragraph with a number keeps it.
        let mut first: HashMap<u32, *const Paragraph> = HashMap::new();
        for section in &self.document.sections {
            let _ = walk_ref(&section.paragraphs, &crate::storage::Unbounded, |node| {
                if let RefNode::Paragraph(paragraph) = node {
                    if let Some(id) = paragraph.instance_id() {
                        first.entry(id).or_insert(paragraph);
                    }
                }
                Ok(())
            });
        }
        let missing: Vec<usize> = (0..targets.len())
            .filter(|&index| {
                let target = &targets[index];
                if !target.linked {
                    return false;
                }
                match (target.id, target.control) {
                    (None, _) => true,
                    (Some(_), Some(_)) => false,
                    (Some(id), None) => self.paragraph_at(&target.place).is_some_and(|paragraph| {
                        first
                            .get(&id)
                            .is_some_and(|first| !std::ptr::eq(*first, paragraph))
                    }),
                }
            })
            .collect();
        if missing.is_empty() {
            return;
        }
        let mut allocator = crate::model::identity::Allocator::new(
            crate::model::identity::used_instance_ids(&self.document),
        );
        for index in missing {
            let target = &mut targets[index];
            let section = target.place.section;
            let Ok((list, at)) = self.bookmark_list_mut(&target.place) else {
                continue;
            };
            let paragraph = &mut list[at];
            target.id = match target.control {
                None => allocator
                    .id()
                    .ok()
                    .inspect(|id| paragraph.set_instance_id(*id)),
                Some(control) => super::clone_identity::give_object_id(
                    &mut paragraph.controls[control],
                    &mut allocator,
                ),
            };
            self.document.sections[section].raw_stream = None;
        }
    }

    /// The list of paragraphs that contains the paragraph at this place.
    fn contents_list_mut(
        &mut self,
        place: &BookmarkPlace,
    ) -> Result<&mut Vec<Paragraph>, HwpError> {
        if place.cell_path.is_empty() {
            return Ok(&mut self.document.sections[place.section].paragraphs);
        }
        self.get_cell_paragraphs_mut_by_path(place.section, place.para, &place.cell_path)
    }

    /// The formats of the styles for a table of contents, with one tab for the page number. As in Hancom's program,
    /// this tab goes to each paragraph, and to the tabs of the style of the title.
    fn contents_formats(
        &mut self,
        command: &ContentsCommand,
        section: usize,
        para: usize,
    ) -> Formats {
        let plain = self.style_formats(0);
        let title = self
            .style_named("차례 제목")
            .map_or(plain, |style| self.style_formats(style));
        let width = self.contents_width(section, para);
        let info = &self.document.doc_info;
        let mut tab = info
            .para_shapes
            .get(title.1 as usize)
            .and_then(|shape| info.tab_defs.get(shape.tab_def_id as usize))
            .cloned()
            .unwrap_or_default();
        tab.raw_data = None;
        if command.auto_tab_right {
            tab.auto_tab_right = true;
            tab.attr |= 2;
        } else {
            tab.tabs.retain(|item| item.position != width);
            let at = tab.tabs.partition_point(|item| item.position < width);
            let item = TabItem {
                position: width,
                tab_type: 1,
                fill_type: command.leader,
            };
            tab.tabs.insert(at, item);
        }
        let tab_def_id = Some(self.document.find_or_create_tab_def(tab));
        let tab = ParaShapeMods {
            tab_def_id,
            ..Default::default()
        };
        let with_tab = |document: &mut Document, (style, shape, letters): (u8, u16, u32)| {
            (
                style,
                document.find_or_create_para_shape(shape, &tab),
                letters,
            )
        };
        let title = with_tab(&mut self.document, title);
        let blank = with_tab(&mut self.document, plain);
        let mut lines = Vec::new();
        for level in 1..=command.levels.clamp(1, LEVELS_WITH_STYLE) {
            let own = self.style_named(&format!("차례 {level}"));
            let base = own.map_or(plain, |style| self.style_formats(style));
            let (style, shape, letters) = with_tab(&mut self.document, base);
            let link = self.document.find_or_create_char_shape(
                letters,
                &CharShapeMods {
                    text_color: Some(LINK_COLOR),
                    underline_type: Some(UnderlineType::Bottom),
                    underline_color: Some(LINK_COLOR),
                    ..Default::default()
                },
            );
            lines.push((style, shape, letters, link));
        }
        self.take_new_formats();
        Formats {
            tab,
            title,
            blank,
            lines,
        }
    }

    /// Makes the styles correct after new formats that no paragraph of the document has yet.
    fn take_new_formats(&mut self) {
        if !self.take_styles_of_format(&[]) {
            self.rebuild_resolved_styles();
        }
    }

    fn style_formats(&self, style: u8) -> (u8, u16, u32) {
        self.document
            .doc_info
            .styles
            .get(style as usize)
            .map_or((0, 0, 0), |found| {
                (style, found.para_shape_id, u32::from(found.char_shape_id))
            })
    }

    /// The width of the text, in the unit of a tab stop (half a HWPUNIT).
    fn contents_width(&self, section: usize, para: usize) -> u32 {
        self.column_width(section, para) * 2
    }

    /// The width of the column that contains this paragraph.
    pub(super) fn column_width(&self, section: usize, para: usize) -> u32 {
        let content = &self.document.sections[section];
        let columns = Self::find_column_def_for_paragraph(&content.paragraphs, para);
        let layout = crate::renderer::page_layout::PageLayoutInfo::from_page_def(
            &content.section_def.page_def,
            &columns,
            self.dpi,
        );
        let width = layout
            .column_areas
            .first()
            .map_or(layout.body_area.width, |area| area.width);
        u32::try_from(crate::renderer::px_to_hwpunit(width, self.dpi)).unwrap_or(0)
    }

    /// A heading that was split leaves an empty paragraph with the number of a heading. It becomes a plain paragraph.
    fn clear_heading_format(&self, paragraph: &mut Paragraph, formats: &Formats) {
        let numbered = self
            .document
            .doc_info
            .para_shapes
            .get(paragraph.para_shape_id as usize)
            .is_some_and(|shape| shape.head_type != HeadType::None);
        if numbered {
            let blank = plain_paragraph("", formats.blank);
            paragraph.style_id = blank.style_id;
            paragraph.para_shape_id = blank.para_shape_id;
            paragraph.char_shapes = blank.char_shapes;
        }
    }

    /// `settle_lines`, and the pages.
    pub(crate) fn settle_paragraphs(
        &mut self,
        place: &BookmarkPlace,
        start: usize,
        changed: &[usize],
        replaced: Option<(Range<usize>, Range<usize>)>,
    ) {
        self.settle_lines(place, start, changed, replaced);
        self.paginate_if_needed();
    }

    /// Calculates the lines of these paragraphs and the positions after them. `start` is the first paragraph whose
    /// position is correct. `changed` are old paragraphs with new text. `replaced` are the places of the paragraphs that
    /// are gone, and the places of the new ones.
    pub(crate) fn settle_lines(
        &mut self,
        place: &BookmarkPlace,
        start: usize,
        changed: &[usize],
        replaced: Option<(Range<usize>, Range<usize>)>,
    ) {
        let section = place.section;
        let new = replaced.as_ref().map(|(_, new)| new.clone());
        self.document.sections[section].raw_stream = None;
        let all: Vec<usize> = changed
            .iter()
            .copied()
            .chain(new.clone().into_iter().flatten())
            .collect();
        if let Some(&(control, _, _)) = place.cell_path.first() {
            let path = &place.cell_path;
            for &para in &all {
                self.reflow_cell_paragraph_by_path(section, place.para, path, para);
            }
            for para in new.into_iter().flatten() {
                let before = para.saturating_sub(1);
                self.recalculate_cell_paragraph_vpos_by_path(
                    section,
                    place.para,
                    path,
                    before,
                    Some(para),
                );
            }
            for &para in changed {
                self.recalculate_cell_paragraph_vpos_by_path(section, place.para, path, para, None);
            }
            self.mark_cell_control_dirty(section, place.para, control);
            // Other sections can show the same header.
            if self.is_header_footer_control(section, place.para, control) {
                self.recompose_section(section);
            } else {
                self.compose_paragraph_of_object(section, place.para);
            }
        } else {
            let ends: Vec<Option<i32>> = changed
                .iter()
                .map(|&para| {
                    crate::renderer::composer::paragraph_flow_end(
                        &self.document.sections[section].paragraphs[para],
                    )
                })
                .collect();
            for &para in &all {
                self.reflow_paragraph(section, para);
            }
            if start == 0 && all.contains(&0) {
                self.place_first_line(section);
            }
            let hwp3_layout = self.document.layout_profile().hwp3_layout();
            let mut recalculate = |start, new, end| {
                crate::renderer::composer::recalculate_section_vpos(
                    &mut self.document.sections[section].paragraphs,
                    start,
                    new,
                    end,
                    &self.styles,
                    self.dpi,
                    hwp3_layout,
                )
            };
            let mut moved: BTreeSet<usize> = changed.iter().copied().collect();
            if new.is_some() {
                moved.extend(recalculate(start, new, None));
            } else {
                for (&para, end) in changed.iter().zip(ends) {
                    moved.extend(recalculate(para, None, end));
                }
            }
            self.compose_changed_paragraphs(section, start, &moved, replaced);
        }
    }

    /// Composes the new, the changed and the moved paragraphs of the text. The other ones stay.
    fn compose_changed_paragraphs(
        &mut self,
        section: usize,
        start: usize,
        moved: &BTreeSet<usize>,
        replaced: Option<(Range<usize>, Range<usize>)>,
    ) {
        let (old, new) = replaced.unwrap_or_default();
        let paragraphs = self.document.sections[section].paragraphs.len();
        // Someone can put paragraphs directly into the document. They do not have a composition yet.
        if self.composed[section].len() + new.len() != paragraphs + old.len() {
            self.recompose_section(section);
            return;
        }
        if !(old.is_empty() && new.is_empty()) {
            self.replace_composed_paragraphs(section, old, new.clone());
            self.invalidate_page_tree_cache();
        }
        for &para in moved.iter().filter(|para| !new.contains(para)) {
            self.recompose_paragraph(section, para);
        }
        self.mark_section_dirty_in_object(section, start);
    }

    /// The first line of a section starts below the space before its paragraph, which can have a new style.
    fn place_first_line(&mut self, section: usize) {
        let paragraph = &mut self.document.sections[section].paragraphs[0];
        let space = self
            .styles
            .para_styles
            .get(paragraph.para_shape_id as usize)
            .map_or(0.0, |style| style.spacing_before);
        let space = crate::renderer::px_to_hwpunit(space, self.dpi);
        let moved = paragraph
            .line_segs
            .first()
            .map_or(0, |line| space - line.vertical_pos);
        for line in &mut paragraph.line_segs {
            line.vertical_pos += moved;
        }
    }

    /// Writes the page numbers until they are correct. `entries` has the target and the paragraph of each line.
    /// Returns the paragraphs that changed.
    fn settle_page_numbers(
        &mut self,
        command: &ContentsCommand,
        place: &BookmarkPlace,
        entries: &[(usize, usize)],
    ) -> HashSet<usize> {
        let mut all = HashSet::new();
        for _ in 0..MAX_PASSES {
            let targets = self.targets_of(command);
            let mut changed = Vec::new();
            let Ok(list) = self.contents_list_mut(place) else {
                break;
            };
            for &(target, para) in entries {
                let page = targets.get(target).map_or(0, |target| target.page);
                if page != 0 && write_page(&mut list[para], page) {
                    changed.push(para);
                }
            }
            if changed.is_empty() {
                break;
            }
            self.settle_paragraphs(place, changed[0], &changed, None);
            all.extend(changed);
        }
        all
    }
}

fn invalid(message: &str) -> HwpError {
    HwpError::InvalidField(message.into())
}

fn kinds_of(command: &ContentsCommand) -> Vec<TargetKind> {
    [
        (make::HEADINGS, TargetKind::Heading),
        (make::TABLES, TargetKind::Table),
        (make::PICTURES, TargetKind::Picture),
        (make::EQUATIONS, TargetKind::Equation),
    ]
    .into_iter()
    .filter(|(bit, _)| command.has(*bit))
    .map(|(_, kind)| kind)
    .collect()
}

/// The titles that Hancom's program writes.
fn title_of(kind: TargetKind) -> &'static str {
    match kind {
        TargetKind::Heading => "<제목 차례>",
        TargetKind::Table => "<표 차례>",
        TargetKind::Picture => "<그림 차례>",
        TargetKind::Equation => "<수식 차례>",
    }
}

fn link_kind(kind: TargetKind) -> LinkKind {
    match kind {
        TargetKind::Heading => LinkKind::Outline,
        TargetKind::Table => LinkKind::Table,
        TargetKind::Picture => LinkKind::Picture,
        TargetKind::Equation => LinkKind::Equation,
    }
}

fn find_contents(paragraphs: &[Paragraph], first: &BookmarkPlace, found: &mut Vec<ContentsInfo>) {
    for (index, paragraph) in paragraphs.iter().enumerate() {
        let mut place = first.clone();
        match place.cell_path.last_mut() {
            Some(entry) => entry.2 = index,
            None => place.para = index,
        }
        for (control_index, control) in paragraph.controls.iter().enumerate() {
            match control {
                Control::Field(field) if field.field_type == FieldType::TableOfContents => {
                    let command = ContentsCommand::parse(&field.command);
                    let end = orphan_end_of(paragraphs, index, field.field_id);
                    let can_update = command.is_some() && end.is_some() && field.field_id != 0;
                    let command = command.unwrap_or(ContentsCommand {
                        make: 0,
                        styles: Vec::new(),
                        levels: 0,
                        auto_tab_right: false,
                        leader: 0,
                        links: false,
                    });
                    found.push(ContentsInfo {
                        field_id: field.field_id,
                        place: place.clone(),
                        end_para: end.map_or(index, |(para, _)| para),
                        can_update,
                        headings: command.has(make::HEADINGS),
                        outline: command.has(make::BY_OUTLINE),
                        levels: command.levels,
                        title_marks: command.has(make::BY_TITLE_MARK),
                        tables: command.has(make::TABLES),
                        pictures: command.has(make::PICTURES),
                        equations: command.has(make::EQUATIONS),
                        leader: command.leader,
                        auto_tab_right: command.auto_tab_right,
                        links: command.links,
                        styles: command.styles,
                    });
                }
                Control::Table(table) if place.cell_path.len() < 8 => {
                    for (cell, content) in table.cells.iter().enumerate() {
                        let mut inner = place.clone();
                        inner.cell_path.push((control_index, cell, 0));
                        find_contents(&content.paragraphs, &inner, found);
                    }
                }
                _ => {}
            }
        }
    }
}

/// The paragraph has no text and no object: only the definitions of the section and similar settings.
fn holds_only_settings(paragraph: &Paragraph) -> bool {
    paragraph.text.is_empty()
        && paragraph.orphan_field_ends.is_empty()
        && paragraph.title_marks.is_empty()
        && paragraph.controls.iter().all(|control| {
            matches!(
                control,
                Control::SectionDef(_)
                    | Control::ColumnDef(_)
                    | Control::Header(_)
                    | Control::Footer(_)
                    | Control::PageNumberPos(_)
                    | Control::PageHide(_)
                    | Control::NewNumber(_)
                    | Control::PageNumCtrl(_)
            )
        })
}

fn plain_paragraph(text: &str, (style, shape, letters): (u8, u16, u32)) -> Paragraph {
    let mut paragraph = Paragraph::new_empty();
    paragraph.style_id = style;
    paragraph.para_shape_id = shape;
    paragraph.text = text.to_string();
    paragraph.has_para_text = !text.is_empty();
    paragraph.rebuild_char_offsets(&[]);
    paragraph.char_shapes = vec![CharShapeRef {
        start_pos: 0,
        char_shape_id: letters,
    }];
    paragraph.invalidate_layout_inputs();
    paragraph
}

/// A new line: the text, a tab and the page number, in a link if `links` is true.
fn line_paragraph(
    target: &ContentsTarget,
    formats: &Formats,
    links: bool,
    link_id: u32,
) -> Paragraph {
    let level = usize::from(target.level.max(1) - 1).min(formats.lines.len() - 1);
    let (style, shape, letters, link_letters) = formats.lines[level];
    let text = format!("{}\t{}", target.line_before_tab(), target.page);
    let mut paragraph = plain_paragraph(&text, (style, shape, letters));
    paragraph.tab_extended = vec![TAB_EXT_PLACEHOLDER];
    let Some(id) = target.id.filter(|_| links && target.linked) else {
        return paragraph;
    };
    let field = contents_link(id, link_kind(target.kind), link_id);
    paragraph.field_ranges = vec![FieldRange {
        start_char_idx: 0,
        end_char_idx: text.chars().count(),
        control_idx: 0,
        end_field_id: tags::FIELD_HYPERLINK,
        inner_slot_count: 0,
    }];
    paragraph.controls = vec![Control::Field(field)];
    paragraph.ctrl_data_records = vec![None];
    paragraph.rebuild_char_offsets(&[0]);
    // The start of the link is 8 units, and its end is before the end of the paragraph.
    let end = paragraph.char_count - 9;
    for (start_pos, char_shape_id) in [(8, link_letters), (end, letters)] {
        paragraph.char_shapes.push(CharShapeRef {
            start_pos,
            char_shape_id,
        });
    }
    paragraph
}

/// A new line with the format of an old one.
fn line_like(template: &Paragraph, target: &ContentsTarget, link_id: u32) -> Paragraph {
    let mut line = template.clone();
    line.set_instance_id(0x8000_0000);
    line.column_type = Default::default();
    line.raw_break_type = 0;
    while !line.orphan_field_ends.is_empty() {
        line.remove_orphan_field_end(0);
    }
    for control in &mut line.controls {
        if let Control::Field(field) = control {
            field.field_id = link_id;
        }
    }
    rewrite_line(&mut line, target);
    write_page(&mut line, target.page.max(1));
    line.invalidate_layout_inputs();
    line
}

fn open_field(paragraph: &mut Paragraph, command: &ContentsCommand, field_id: u32) {
    let field = Control::Field(contents_field(command, field_id));
    paragraph.shift_for_inline_control_insert(0, 0);
    paragraph.char_count += 8;
    paragraph.controls.insert(0, field);
    paragraph.align_ctrl_data_records();
    paragraph.has_para_text = true;
}

fn close_field(paragraph: &mut Paragraph, field_id: u32) {
    let at = paragraph.text.chars().count();
    paragraph.shift_for_control_slot_insert(at);
    paragraph.char_count += 8;
    paragraph.orphan_field_ends.push(OrphanFieldEnd {
        char_idx: at,
        begin_id_ref: field_id,
        field_id: tags::FIELD_TOC,
        begin_ctrl_id: tags::FIELD_TOC,
        memo_index: 0,
    });
    paragraph.has_para_text = true;
    paragraph.invalidate_layout_inputs();
}

/// If the end of the field is not in the last paragraph, it goes there.
fn move_field_end(paragraphs: &mut [Paragraph], field_id: u32) {
    let found = paragraphs.iter().enumerate().find_map(|(para, paragraph)| {
        let end = paragraph
            .orphan_field_ends
            .iter()
            .position(|end| end.begin_id_ref == field_id)?;
        Some((para, end))
    });
    let last = paragraphs.len() - 1;
    if let Some((para, end)) = found.filter(|(para, _)| *para != last) {
        let mut mark = paragraphs[para].orphan_field_ends[end].clone();
        paragraphs[para].remove_orphan_field_end(end);
        close_field(&mut paragraphs[last], field_id);
        mark.char_idx = paragraphs[last].text.chars().count();
        if let Some(new) = paragraphs[last].orphan_field_ends.last_mut() {
            *new = mark;
        }
    }
}

/// The letters of a text without the spaces, for a comparison.
fn key_of(text: &str) -> String {
    text.chars()
        .filter(|ch| !ch.is_whitespace() && !ch.is_control())
        .collect()
}

/// The place of the last tab and of the page number after it, as positions of letters.
fn page_part(text: &[char]) -> Option<(usize, Range<usize>)> {
    let tab = text.iter().rposition(|ch| *ch == '\t')?;
    let digit = |ch: &char| ch.is_ascii_digit();
    let start = tab + 1 + text[tab + 1..].iter().position(digit)?;
    let end = start + text[start..].iter().take_while(|ch| digit(ch)).count();
    // Text after the tab that is not a page number, for example a second column.
    let others = text[tab + 1..start].iter().chain(&text[end..]);
    let short = others.filter(|ch| !ch.is_whitespace()).count() <= 4;
    short.then_some((tab, start..end))
}

fn line_text(paragraph: &Paragraph) -> String {
    let chars: Vec<char> = paragraph.text.chars().collect();
    let end = page_part(&chars).map_or(chars.len(), |(tab, _)| tab);
    let text: String = chars[..end].iter().collect();
    text.trim().to_string()
}

fn old_line(paragraph: &Paragraph, para: usize, field_id: u32) -> Option<OldLine> {
    let chars: Vec<char> = paragraph.text.chars().collect();
    page_part(&chars)?;
    // The field ends inside this paragraph, so a part of it is other text.
    let ends_before = paragraph
        .orphan_field_ends
        .iter()
        .any(|end| end.begin_id_ref == field_id && end.char_idx < chars.len());
    if ends_before {
        return None;
    }
    let key = key_of(&line_text(paragraph));
    let link = paragraph.controls.iter().find_map(|control| match control {
        Control::Field(field) if field.field_type == FieldType::Hyperlink => {
            command_object_id(&field.command)
        }
        _ => None,
    });
    // Hancom's program writes no text for a caption that starts with an empty paragraph.
    (!key.is_empty() || link.is_some()).then_some(OldLine { para, key, link })
}

/// Finds the old line of each target, and the targets before the table of contents that it must not add.
///
/// The author can remove the lines of a cover or a summary. So a list that has no line for a target before the table
/// of contents does not get one.
fn find_lines(
    old: &[OldLine],
    targets: &[ContentsTarget],
    place: &BookmarkPlace,
) -> (Vec<Option<usize>>, Vec<usize>) {
    let is_front = |target: &ContentsTarget| {
        (target.place.section, target.place.para) < (place.section, place.para)
    };
    let mut matches = vec![None; targets.len()];
    let own = |group: &[usize]| -> Vec<&ContentsTarget> {
        group.iter().map(|index| &targets[*index]).collect()
    };
    let (front, rest): (Vec<usize>, Vec<usize>) =
        (0..targets.len()).partition(|index| is_front(&targets[*index]));
    for (index, line) in rest.iter().zip(match_lines(old, &own(&rest))) {
        matches[*index] = line;
    }
    let mut skipped = Vec::new();
    for group in front.chunk_by(|a, b| targets[*a].kind == targets[*b].kind) {
        let start = matches[..group[0]].iter().flatten().max();
        let start = start.map_or(0, |line| line + 1);
        let end = matches[group[0]..].iter().flatten().min().copied();
        let lines = start..end.unwrap_or(old.len()).max(start);
        let found = match_lines(&old[lines.clone()], &own(group));
        if found.iter().all(Option::is_none) {
            skipped.extend(group);
        }
        for (index, line) in group.iter().zip(found) {
            matches[*index] = line.map(|line| lines.start + line);
        }
    }
    keep_renamed_lines(old, targets, &skipped, &mut matches);
    (matches, skipped)
}

/// Between two lines that stay, an old line and a new one with the same number are the same heading with another text.
fn keep_renamed_lines(
    old: &[OldLine],
    targets: &[ContentsTarget],
    skipped: &[usize],
    matches: &mut [Option<usize>],
) {
    let mut free = 0;
    for index in 0..matches.len() {
        if let Some(line) = matches[index] {
            free = line + 1;
            continue;
        }
        let line = key_of(&targets[index].line());
        let Some(number) = number_of(&line).filter(|_| !skipped.contains(&index)) else {
            continue;
        };
        let end = matches[index..].iter().flatten().next().copied();
        let same = (free..end.unwrap_or(old.len()))
            .find(|line| number_of(&old[*line].key) == Some(number));
        if let Some(line) = same {
            matches[index] = Some(line);
            free = line + 1;
        }
    }
}

/// The number at the start of a line without spaces, for example `1.`, `2)` or `<표3>`.
fn number_of(key: &str) -> Option<&str> {
    let start = key
        .char_indices()
        .take(5)
        .find(|(_, ch)| ch.is_numeric())?
        .0;
    let rest = &key[start..];
    let digits = rest.find(|ch: char| !ch.is_numeric()).unwrap_or(rest.len());
    let close = rest[digits..]
        .chars()
        .next()
        .filter(|ch| !ch.is_alphanumeric())
        .map_or(0, char::len_utf8);
    Some(&key[..start + digits + close])
}

/// Finds the old line of each target. The order of the lines stays. A line with the same text or the same link is a
/// better match than a line with the same text after another number.
fn match_lines(old: &[OldLine], targets: &[&ContentsTarget]) -> Vec<Option<usize>> {
    struct New {
        full: String,
        title: String,
        id: Option<u32>,
    }
    let new: Vec<New> = targets
        .iter()
        .map(|target| New {
            full: key_of(&target.line()),
            title: key_of(&target.text),
            id: target.id,
        })
        .collect();
    let score = |old: &OldLine, new: &New| -> u32 {
        if old.key == new.full || (old.link.is_some() && old.link == new.id) {
            return 2;
        }
        let number = old.key.strip_suffix(new.title.as_str());
        u32::from(number.is_some_and(|number| {
            number.chars().count() <= 8 && !number.chars().any(char::is_alphabetic)
                || new
                    .full
                    .strip_suffix(new.title.as_str())
                    .is_some_and(|own| {
                        !own.is_empty() && number.chars().count() == own.chars().count()
                    })
        }))
    };
    let mut result = vec![None; new.len()];
    let start = old
        .iter()
        .zip(&new)
        .take_while(|(old, new)| score(old, new) == 2)
        .count();
    result[..start]
        .iter_mut()
        .enumerate()
        .for_each(|(index, found)| *found = Some(index));
    let end = old[start..]
        .iter()
        .rev()
        .zip(new[start..].iter().rev())
        .take_while(|(old, new)| score(old, new) == 2)
        .count();
    for back in 1..=end {
        result[new.len() - back] = Some(old.len() - back);
    }
    let (rows, columns) = (old.len() - end - start, new.len() - end - start);
    if rows == 0 || columns == 0 || rows.saturating_mul(columns) > MAX_COMPARISONS {
        return result;
    }
    // The best total score of the lines from here to the end.
    let width = columns + 1;
    let mut best = vec![0u32; (rows + 1) * width];
    for row in (0..rows).rev() {
        for column in (0..columns).rev() {
            let own = score(&old[start + row], &new[start + column]);
            let both = if own > 0 {
                best[(row + 1) * width + column + 1] + own
            } else {
                0
            };
            best[row * width + column] = both
                .max(best[(row + 1) * width + column])
                .max(best[row * width + column + 1]);
        }
    }
    let (mut row, mut column) = (0, 0);
    while row < rows && column < columns {
        let here = best[row * width + column];
        let own = score(&old[start + row], &new[start + column]);
        if own > 0 && here == best[(row + 1) * width + column + 1] + own {
            result[start + column] = Some(start + row);
            row += 1;
            column += 1;
        } else if here == best[(row + 1) * width + column] {
            row += 1;
        } else {
            column += 1;
        }
    }
    result
}

/// The list that starts with this paragraph, if it is a title.
fn title_kind(paragraph: &Paragraph) -> Option<TargetKind> {
    let key: String = key_of(&paragraph.text)
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .collect();
    let name = key
        .strip_suffix("차례")
        .or_else(|| key.strip_suffix("목차"))?;
    match name {
        "" | "제목" => Some(TargetKind::Heading),
        "표" => Some(TargetKind::Table),
        "그림" => Some(TargetKind::Picture),
        "수식" => Some(TargetKind::Equation),
        _ => None,
    }
}

/// Puts the old paragraphs and the new lines in order.
fn arrange(
    list: &[Paragraph],
    region: &Range<usize>,
    old: &[OldLine],
    targets: &[ContentsTarget],
    matches: &[Option<usize>],
    skipped: &[usize],
    command: &ContentsCommand,
) -> Vec<Slot> {
    let gone: HashSet<usize> = old
        .iter()
        .enumerate()
        .filter(|(line, _)| !matches.contains(&Some(*line)))
        .map(|(_, line)| line.para)
        .collect();
    let mut slots: Vec<Slot> = region.clone().map(Slot::Kept).collect();
    let position = |slots: &[Slot], slot: Slot| slots.iter().position(|other| *other == slot);
    // New lines go before the last paragraph if it is no line: it is the blank end of the field.
    let last = region.end - 1;
    let last_is_line = old.last().is_some_and(|line| line.para == last);
    for kind in kinds_of(command) {
        let own: Vec<usize> = (0..targets.len())
            .filter(|index| targets[*index].kind == kind && !skipped.contains(index))
            .collect();
        let mut before: Option<Slot> = None;
        for (at, &index) in own.iter().enumerate() {
            if let Some(line) = matches[index] {
                before = Some(Slot::Kept(old[line].para));
                continue;
            }
            let next = own[at + 1..]
                .iter()
                .find_map(|index| matches[*index])
                .map(|line| Slot::Kept(old[line].para));
            let place = if let Some(before) = before {
                position(&slots, before).map(|at| at + 1)
            } else if let Some(next) = next {
                position(&slots, next)
            } else {
                let title = slots.iter().position(|slot| {
                    matches!(slot, Slot::Kept(para) if title_kind(&list[*para]) == Some(kind))
                });
                match title {
                    Some(title) => Some(title + 1),
                    None if kind == TargetKind::Heading => Some(1),
                    None => {
                        // The document has the first caption of this kind.
                        let end = slots.len() - usize::from(!last_is_line);
                        let blank = end.checked_sub(1).and_then(|at| slots.get(at)).is_some_and(
                            |slot| matches!(slot, Slot::Kept(para) if list[*para].text.is_empty()),
                        );
                        let mut new = vec![Slot::Title(kind)];
                        if !blank {
                            new.insert(0, Slot::Blank);
                        }
                        let count = new.len();
                        slots.splice(end..end, new);
                        Some(end + count)
                    }
                }
            };
            let place = place.unwrap_or(slots.len()).min(slots.len());
            slots.insert(place, Slot::Line(index));
            before = Some(Slot::Line(index));
        }
    }
    let first = region.start;
    slots.retain(|slot| {
        let Slot::Kept(para) = slot else {
            return true;
        };
        // The first and the last paragraph have the marks of the field.
        let marks = *para == first || !list[*para].orphan_field_ends.is_empty();
        !gone.contains(para) || marks || !is_plain_line(&list[*para])
    });
    slots
}

/// The paragraph has only a line, so nothing else goes away with it.
fn is_plain_line(paragraph: &Paragraph) -> bool {
    paragraph.controls.iter().all(
        |control| matches!(control, Control::Field(field) if field.field_type == FieldType::Hyperlink),
    )
}

/// A line of the same list and level. The nearest one before the new line is the best.
fn template_for<'a>(
    templates: &'a [(usize, Paragraph)],
    targets: &[ContentsTarget],
    target: usize,
) -> Option<&'a Paragraph> {
    let own = &targets[target];
    templates
        .iter()
        .filter(|(other, line)| {
            let other = &targets[*other];
            (other.kind, other.level, other.linked) == (own.kind, own.level, own.linked)
                && is_plain_line(line)
        })
        .min_by_key(|(other, _)| {
            let style = targets[*other].style != own.style;
            (style, *other > target, other.abs_diff(target))
        })
        .map(|(_, line)| line)
}

/// Gives a line the text and the link of its target. Spaces of the author before the text stay.
fn rewrite_line(paragraph: &mut Paragraph, target: &ContentsTarget) -> bool {
    let mut changed = false;
    let chars: Vec<char> = paragraph.text.chars().collect();
    let new = target.line_before_tab();
    if let Some((tab, _)) = page_part(&chars) {
        let old: String = chars[..tab].iter().collect();
        if old.trim() != new.trim() {
            let lead = chars[..tab]
                .iter()
                .take_while(|ch| ch.is_whitespace())
                .count();
            let new = if lead > 0 { new.trim_start() } else { &new };
            paragraph.replace_field_text(lead, tab - lead, new, None);
            forget_tab_widths(paragraph);
            changed = true;
        }
    }
    if let Some(id) = target.id {
        for control in &mut paragraph.controls {
            let Control::Field(field) = control else {
                continue;
            };
            let other = command_object_id(&field.command).is_some_and(|old| old != id);
            if field.field_type == FieldType::Hyperlink && other {
                field.command = object_link_command(id, link_kind(target.kind));
                field.raw_parameters_xml = None;
                for item in &mut field.parameters.items {
                    if let Parameter::String { name, value, .. } = item {
                        if name.as_deref() == Some("Command") {
                            *value = field.command.clone();
                        }
                    }
                }
                changed = true;
            }
        }
    }
    changed
}

/// Writes the page number of a line. Returns false if it is correct.
fn write_page(paragraph: &mut Paragraph, page: u32) -> bool {
    let chars: Vec<char> = paragraph.text.chars().collect();
    let Some((_, digits)) = page_part(&chars) else {
        return false;
    };
    let old: String = chars[digits.clone()].iter().collect();
    let new = page.to_string();
    if old == new {
        return false;
    }
    paragraph.replace_field_text(digits.start, digits.len(), &new, None);
    if old.len() != new.len() {
        forget_tab_widths(paragraph);
    }
    true
}

/// The width of a tab that a file saved is not correct for another text.
fn forget_tab_widths(paragraph: &mut Paragraph) {
    let tabs = paragraph.text.chars().filter(|ch| *ch == '\t').count();
    paragraph.tab_extended = vec![TAB_EXT_PLACEHOLDER; tabs];
    paragraph.invalidate_layout_inputs();
}

/// Removes the text and the link of a line whose paragraph must stay.
fn clear_line(paragraph: &mut Paragraph) {
    let links: Vec<usize> = paragraph
        .controls
        .iter()
        .enumerate()
        .filter(|(_, control)| {
            matches!(control, Control::Field(field) if field.field_type == FieldType::Hyperlink)
        })
        .map(|(index, _)| index)
        .collect();
    for link in links.into_iter().rev() {
        paragraph.unwrap_field_control(link);
    }
    let length = paragraph.text.chars().count();
    paragraph.replace_text_keeping_slots(0, length, "", None, false);
    paragraph.invalidate_layout_inputs();
}
