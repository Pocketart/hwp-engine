//! Cross references: the targets, a new reference, and the update of all references of the document.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::document_core::queries::bookmark_query::{
    bookmark_name, field_spans_of, insert_single_field, BookmarkPlace, PlaceVisit,
};
use crate::document_core::queries::contents_targets::{
    caption_text, heading_text, line_text, ContentsTarget, HeadingFilter, TargetKind,
};
use crate::document_core::DocumentCore;
use crate::error::HwpError;
use crate::model::control::{AutoNumberType, Control, FieldType};
use crate::model::cross_reference::{
    reference_field, ReferenceCommand, ReferenceContent, ReferenceKey, ReferenceKind,
};
use crate::model::event::DocumentEvent;
use crate::model::paragraph::Paragraph;
use crate::model::shape::Caption;

/// A new page number can move the pages again.
const MAX_PASSES: usize = 6;
/// Hancom's program has ten outline levels.
const OUTLINE_LEVELS: u8 = 10;

/// Something that a reference can name, with all that a reference can show.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceTarget {
    pub kind: ReferenceKind,
    /// The paragraph of the heading or the bookmark, or the paragraph that contains the object or the note.
    pub place: BookmarkPlace,
    /// The object, the note or the bookmark in that paragraph.
    pub control: Option<usize>,
    /// The outline level of a heading, from 1. It is 0 for other targets.
    pub level: u8,
    /// The number, or the name of a bookmark. It is empty if the target has none.
    pub number: String,
    /// The heading, the caption, the note or the text of a bookmark.
    pub text: String,
    /// The number that the page shows. 0 if it is not known.
    pub page: u32,
    /// What a reference to this can show.
    pub contents: &'static [ReferenceContent],
}

/// The target of a new reference: the values from [`ReferenceTarget`]. All of them together are good too.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceTargetAddress {
    pub kind: ReferenceKind,
    pub place: BookmarkPlace,
    #[serde(default)]
    pub control: Option<usize>,
    /// The text that the user saw. After an edit, another target can be at this place. Then nothing changes.
    #[serde(default)]
    pub text: Option<String>,
}

/// A new reference.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewReference {
    pub place: BookmarkPlace,
    /// The number of characters before the reference in its paragraph.
    pub offset: usize,
    /// `offset` is the place of the caret in the editor, which also counts the objects in the line.
    #[serde(default)]
    pub at_caret: bool,
    pub target: ReferenceTargetAddress,
    pub content: ReferenceContent,
    #[serde(default)]
    pub link: bool,
}

/// A cross reference in the document.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceInfo {
    pub field_id: u32,
    pub place: BookmarkPlace,
    pub control: usize,
    /// The text of the reference in its paragraph.
    pub start: usize,
    pub end: usize,
    pub text: String,
    /// `None` if the command has a form that this engine does not know.
    pub kind: Option<ReferenceKind>,
    pub content: Option<ReferenceContent>,
    pub link: bool,
    /// The document has the target.
    pub found: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferencesReport {
    pub ok: bool,
    pub total: usize,
    /// The references with a new text.
    pub changed: usize,
    /// The references that keep their old text, because the document has no such target or no such value.
    pub unresolved: Vec<ReferenceInfo>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceInserted {
    pub ok: bool,
    /// Why nothing changed: `insideField`, `noTarget` or `noContent`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<&'static str>,
    pub field_id: u32,
    pub start: usize,
    pub end: usize,
    pub text: String,
}

impl ReferenceInserted {
    fn refused(reason: &'static str) -> Self {
        Self {
            reason: Some(reason),
            ..Self::default()
        }
    }
}

/// The place that a link or a reference goes to.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferencePlace {
    pub place: BookmarkPlace,
    pub control: Option<usize>,
    pub offset: usize,
    pub page: u32,
}

/// Objects have one common range of numbers. A picture with the caption of a table is a table for a reference.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Wanted {
    Object(u32),
    Paragraph(u32),
    Footnote(u32),
    Endnote(u32),
    Bookmark(String),
}

impl Wanted {
    fn of(command: &ReferenceCommand) -> Option<Self> {
        if !command.file.is_empty() {
            return None;
        }
        Some(match (&command.key, command.kind) {
            (ReferenceKey::Bookmark(name), _) => Self::Bookmark(name.clone()),
            (ReferenceKey::Id(id), ReferenceKind::Heading) => Self::Paragraph(*id),
            (ReferenceKey::Id(id), ReferenceKind::Footnote) => Self::Footnote(*id),
            (ReferenceKey::Id(id), ReferenceKind::Endnote) => Self::Endnote(*id),
            (ReferenceKey::Id(id), _) => Self::Object(*id),
        })
    }
}

/// A target with its position in the order of the document.
struct Found {
    order: usize,
    place: BookmarkPlace,
    control: Option<usize>,
    /// The position in the paragraph, for a note or a bookmark.
    offset: Option<usize>,
    number: Option<String>,
    text: Option<String>,
}

struct Reference {
    order: usize,
    info: ReferenceInfo,
    command: Option<ReferenceCommand>,
}

impl DocumentCore {
    /// Everything that a new reference can name. The objects are those of a list of tables, also without a caption.
    pub fn reference_targets_native(&self) -> Vec<ReferenceTarget> {
        let filter = HeadingFilter {
            outline_levels: OUTLINE_LEVELS,
            ..HeadingFilter::default()
        };
        let mut targets: Vec<ReferenceTarget> = self
            .contents_targets(&filter)
            .into_iter()
            .map(|target| self.contents_reference_target(target))
            .collect();
        let pages = self.shown_pages();
        self.visit_places(&mut |visit| {
            let Some(control) = visit.control else {
                return;
            };
            let owner = &visit.paragraphs[visit.para].controls[control];
            let kind = match owner {
                Control::Footnote(_) => ReferenceKind::Footnote,
                Control::Endnote(_) => ReferenceKind::Endnote,
                Control::Bookmark(_) => ReferenceKind::Bookmark,
                Control::Field(field) if field.field_type == FieldType::Bookmark => {
                    ReferenceKind::Bookmark
                }
                _ => return,
            };
            let found = describe(visit, 0);
            targets.push(ReferenceTarget {
                kind,
                page: self.page_of_found(&pages, &found),
                place: found.place,
                control: found.control,
                level: 0,
                number: found.number.unwrap_or_default(),
                text: match owner {
                    Control::Footnote(note) => note_text(&note.paragraphs),
                    Control::Endnote(note) => note_text(&note.paragraphs),
                    _ => found.text.unwrap_or_default(),
                },
                contents: kind.contents(),
            });
        });
        targets
    }

    fn contents_reference_target(&self, target: ContentsTarget) -> ReferenceTarget {
        let kind = match target.kind {
            TargetKind::Heading => ReferenceKind::Heading,
            TargetKind::Table => ReferenceKind::Table,
            TargetKind::Picture => ReferenceKind::Picture,
            TargetKind::Equation => ReferenceKind::Equation,
        };
        let number = match target.control {
            None => target.marker,
            Some(control) => self
                .paragraph_at(&target.place)
                .and_then(|paragraph| caption_of(paragraph.controls.get(control)?))
                .and_then(caption_number)
                .or(target.number.map(|number| number.to_string()))
                .unwrap_or_default(),
        };
        ReferenceTarget {
            kind,
            place: target.place,
            control: target.control,
            level: if kind == ReferenceKind::Heading {
                target.level
            } else {
                0
            },
            number,
            text: target.text,
            page: target.page,
            contents: kind.contents(),
        }
    }

    /// All cross references, in the order of the document.
    pub fn cross_references_native(&self) -> Vec<ReferenceInfo> {
        let mut references = self.collect_references();
        let targets = self.find_wanted(
            references
                .iter()
                .filter_map(|reference| reference.command.as_ref().and_then(Wanted::of)),
        );
        for reference in &mut references {
            let wanted = reference.command.as_ref().and_then(Wanted::of);
            reference.info.found = wanted.is_some_and(|wanted| targets.contains_key(&wanted));
        }
        references
            .into_iter()
            .map(|reference| reference.info)
            .collect()
    }

    /// Puts a reference at a place in the text. It gets the format of the text before it.
    pub fn insert_cross_reference_native(
        &mut self,
        new: &NewReference,
    ) -> Result<ReferenceInserted, HwpError> {
        self.finish_viewport_layout();
        let place = &new.place;
        let (list, index) = self.bookmark_list_mut(place)?;
        let paragraph = list
            .get(index)
            .ok_or_else(|| invalid("the paragraph does not exist"))?;
        // An object after the caret stays after the reference.
        let (offset, next_object) = if new.at_caret {
            let (offset, next) = Self::control_insert_point_at_caret(paragraph, new.offset)?;
            let positions = paragraph.control_text_positions();
            (
                offset,
                Some(next).filter(|next| positions.get(*next) == Some(&offset)),
            )
        } else {
            (new.offset, None)
        };
        if offset > paragraph.text.chars().count() {
            return Err(invalid("the place is after the end of the paragraph"));
        }
        // The next update of such a field would remove the reference.
        let inside = field_spans_of(list, |field| {
            !matches!(
                field.field_type,
                FieldType::Bookmark | FieldType::ClickHere | FieldType::Memo
            )
        })
        .into_iter()
        .any(|(start, end)| start < (index, offset) && (index, offset) < end);
        if inside {
            return Ok(ReferenceInserted::refused("insideField"));
        }
        if !new.target.kind.contents().contains(&new.content) {
            return Ok(ReferenceInserted::refused("noContent"));
        }
        if !self.is_target_of_user(&new.target) {
            return Ok(ReferenceInserted::refused("noTarget"));
        }
        let Some(key) = self.reference_key(&new.target)? else {
            return Ok(ReferenceInserted::refused("noTarget"));
        };
        let command = ReferenceCommand::new(key, new.target.kind, new.content, new.link);
        let Some(text) = self.new_reference_text(&command, place, offset) else {
            return Ok(ReferenceInserted::refused("noContent"));
        };
        let field_id = self.next_click_here_field_id();
        let (list, index) = self.bookmark_list_mut(place)?;
        let paragraph = &mut list[index];
        paragraph.replace_text_at_control_boundary(
            offset,
            0,
            &text,
            None,
            new.at_caret,
            next_object,
        );
        let end = offset + text.chars().count();
        let control =
            insert_single_field(paragraph, reference_field(&command, field_id), offset, end);
        paragraph.invalidate_layout_inputs();
        self.shift_active_field(place, control, true);
        self.settle_references(&[place.clone()]);
        self.refresh_references(Some(field_id));
        let text = self
            .collect_references()
            .into_iter()
            .find(|reference| reference.info.field_id == field_id)
            .map_or(text, |reference| reference.info.text);
        self.report_reference(place, field_id);
        Ok(ReferenceInserted {
            ok: true,
            reason: None,
            field_id,
            start: offset,
            end: offset + text.chars().count(),
            text,
        })
    }

    /// Gives each reference the value of its target. A reference without a target keeps its text.
    pub fn update_cross_references_native(&mut self) -> Result<ReferencesReport, HwpError> {
        self.finish_viewport_layout();
        Ok(self.refresh_references(None))
    }

    /// The place that a link of a table of contents, a link to a bookmark or a cross reference goes to. `command` is
    /// the command of its field.
    pub fn reference_place_native(&self, command: &str) -> Option<ReferencePlace> {
        let wanted = match ReferenceCommand::parse(command) {
            Some(command) => vec![Wanted::of(&command)?],
            None => link_targets(command),
        };
        let mut found = self.find_wanted(wanted.iter().cloned());
        let found = wanted.iter().find_map(|wanted| found.remove(wanted))?;
        Some(ReferencePlace {
            page: self.page_of_found(&self.shown_pages(), &found),
            place: found.place,
            control: found.control,
            offset: found.offset.unwrap_or(0),
        })
    }

    fn is_target_of_user(&self, target: &ReferenceTargetAddress) -> bool {
        let Some(text) = &target.text else {
            return true;
        };
        self.reference_targets_native().iter().any(|found| {
            (found.kind, found.control) == (target.kind, target.control)
                && found.place == target.place
                && found.text == *text
        })
    }

    /// The number or the name for the command. It gives a number to a target that has none.
    fn reference_key(
        &mut self,
        target: &ReferenceTargetAddress,
    ) -> Result<Option<ReferenceKey>, HwpError> {
        let (list, index) = self.bookmark_list_mut(&target.place)?;
        let Some(paragraph) = list.get(index) else {
            return Ok(None);
        };
        let control = target
            .control
            .and_then(|control| paragraph.controls.get(control));
        let kind = match (target.kind, control) {
            (ReferenceKind::Bookmark, Some(control)) => {
                return Ok(bookmark_name(control).cloned().map(ReferenceKey::Bookmark));
            }
            (ReferenceKind::Footnote, Some(Control::Footnote(note))) if note.instance_id != 0 => {
                return Ok(Some(ReferenceKey::Id(note.instance_id)));
            }
            (ReferenceKind::Endnote, Some(Control::Endnote(note))) if note.instance_id != 0 => {
                return Ok(Some(ReferenceKey::Id(note.instance_id)));
            }
            (ReferenceKind::Footnote, Some(Control::Footnote(_)))
            | (ReferenceKind::Endnote, Some(Control::Endnote(_))) => {
                let id = self.new_instance_id()?;
                let (list, index) = self.bookmark_list_mut(&target.place)?;
                let control = target.control.unwrap_or_default();
                match &mut list[index].controls[control] {
                    Control::Footnote(note) => note.instance_id = id,
                    Control::Endnote(note) => note.instance_id = id,
                    _ => return Ok(None),
                }
                self.document.sections[target.place.section].raw_stream = None;
                return Ok(Some(ReferenceKey::Id(id)));
            }
            (ReferenceKind::Heading, None) => TargetKind::Heading,
            (ReferenceKind::Table, Some(_)) => TargetKind::Table,
            (ReferenceKind::Picture, Some(_)) => TargetKind::Picture,
            (ReferenceKind::Equation, Some(_)) => TargetKind::Equation,
            _ => return Ok(None),
        };
        let filter = HeadingFilter {
            outline_levels: OUTLINE_LEVELS,
            ..HeadingFilter::default()
        };
        let found = self.contents_targets(&filter).into_iter().find(|found| {
            found.kind == kind && found.place == target.place && found.control == target.control
        });
        let mut found: Vec<ContentsTarget> = found.into_iter().collect();
        self.give_ids(&mut found, true);
        Ok(found
            .first()
            .and_then(|found| found.id)
            .map(ReferenceKey::Id))
    }

    fn new_instance_id(&self) -> Result<u32, HwpError> {
        crate::model::identity::Allocator::new(crate::model::identity::used_instance_ids(
            &self.document,
        ))
        .id()
        .map_err(|_| invalid("the document has no free number"))
    }

    fn new_reference_text(
        &self,
        command: &ReferenceCommand,
        place: &BookmarkPlace,
        offset: usize,
    ) -> Option<String> {
        let wanted = Wanted::of(command)?;
        let found = self
            .find_wanted(std::iter::once(wanted.clone()))
            .remove(&wanted)?;
        let order = self.order_of(place, offset);
        self.text_of(command, &found, place, order, &self.shown_pages())
    }

    /// The position of a place in the order of `visit_places`.
    fn order_of(&self, place: &BookmarkPlace, offset: usize) -> usize {
        let (mut order, mut here) = (0, 0);
        self.visit_places(&mut |visit| {
            order += 1;
            if visit.place == place {
                let positions = visit
                    .control
                    .map(|control| visit.paragraphs[visit.para].control_text_positions()[control]);
                if positions.is_none_or(|position| position < offset) {
                    here = order;
                }
            }
        });
        here
    }

    fn collect_references(&self) -> Vec<Reference> {
        let mut references = Vec::new();
        let mut order = 0;
        self.visit_places(&mut |visit| {
            order += 1;
            let paragraph = &visit.paragraphs[visit.para];
            let Some(control) = visit.control else {
                return;
            };
            let Control::Field(field) = &paragraph.controls[control] else {
                return;
            };
            if field.field_type != FieldType::CrossRef {
                return;
            }
            // A reference over more than one paragraph has no range here. It stays as it is.
            let range = paragraph
                .field_ranges
                .iter()
                .find(|range| range.control_idx == control);
            let command = range.and_then(|_| ReferenceCommand::parse(&field.command));
            let (start, end) = range.map_or((0, 0), |r| (r.start_char_idx, r.end_char_idx));
            // A person deleted its text. An update does not bring it back.
            if range.is_some() && start == end {
                return;
            }
            references.push(Reference {
                order,
                info: ReferenceInfo {
                    field_id: field.field_id,
                    place: visit.place.clone(),
                    control,
                    start,
                    end,
                    text: characters(paragraph, start, end),
                    kind: command.as_ref().map(|command| command.kind),
                    content: command.as_ref().map(|command| command.content),
                    link: command.as_ref().is_some_and(|command| command.link),
                    found: false,
                },
                command,
            });
        });
        references
    }

    /// Finds the first target with each number or name.
    fn find_wanted(&self, wanted: impl Iterator<Item = Wanted>) -> HashMap<Wanted, Found> {
        let wanted: HashSet<Wanted> = wanted.collect();
        let mut found = HashMap::new();
        if wanted.is_empty() {
            return found;
        }
        let mut order = 0;
        self.visit_places(&mut |visit| {
            order += 1;
            let paragraph = &visit.paragraphs[visit.para];
            let key = match visit.control {
                None => paragraph.instance_id().map(Wanted::Paragraph),
                Some(control) => match &paragraph.controls[control] {
                    Control::Footnote(note) => Some(Wanted::Footnote(note.instance_id)),
                    Control::Endnote(note) => Some(Wanted::Endnote(note.instance_id)),
                    Control::Table(table) => Some(Wanted::Object(table.common.instance_id)),
                    Control::Picture(picture) => Some(Wanted::Object(picture.common.instance_id)),
                    Control::Equation(equation) => {
                        Some(Wanted::Object(equation.common.instance_id))
                    }
                    Control::Shape(shape) => Some(Wanted::Object(shape.common().instance_id)),
                    other => bookmark_name(other).cloned().map(Wanted::Bookmark),
                },
            };
            if let Some(key) = key.filter(|key| wanted.contains(key)) {
                found.entry(key).or_insert_with(|| describe(visit, order));
            }
        });
        // An object without a caption has its number from its position in the document.
        let bare: Vec<&mut Found> = found
            .iter_mut()
            .filter(|(key, found)| matches!(key, Wanted::Object(_)) && found.number.is_none())
            .map(|(_, found)| found)
            .collect();
        if !bare.is_empty() {
            let objects = self.collect_targets(&HeadingFilter::default());
            for found in bare {
                let same = |target: &&ContentsTarget| {
                    target.place == found.place && target.control == found.control
                };
                if let Some(target) = objects.iter().find(same) {
                    found.number = target.number.map(|number| number.to_string());
                    found.text.get_or_insert_with(|| target.text.clone());
                }
            }
        }
        found
    }

    fn page_of_found(
        &self,
        pages: &crate::document_core::queries::contents_targets::ShownPages,
        found: &Found,
    ) -> u32 {
        match found.offset {
            Some(offset) => self.shown_page_of_text(pages, &found.place, offset),
            None => self.shown_page_of(pages, &found.place, found.control),
        }
    }

    /// As Hancom's program decides it: by the numbers of the two paragraphs in their own lists. The body, a cell, a text
    /// box and a note are lists. With the same number in two lists, the target is below.
    fn is_above(&self, target: &Found, own: &BookmarkPlace, own_order: usize) -> bool {
        let index = |place: &BookmarkPlace| match place.cell_path.last() {
            Some(entry) => entry.2,
            None if place.header_footer.is_some() => place.para,
            // The sections are one list.
            None => {
                let before = &self.document.sections[..place.section];
                before.iter().map(|s| s.paragraphs.len()).sum::<usize>() + place.para
            }
        };
        let list = |place: &BookmarkPlace| {
            let mut list = place.clone();
            match list.cell_path.last_mut() {
                Some(entry) => entry.2 = 0,
                None => (list.section, list.para) = (0, 0),
            }
            list
        };
        match index(&target.place).cmp(&index(own)) {
            Ordering::Equal => list(&target.place) == list(own) && target.order <= own_order,
            order => order == Ordering::Less,
        }
    }

    fn text_of(
        &self,
        command: &ReferenceCommand,
        found: &Found,
        place: &BookmarkPlace,
        order: usize,
        pages: &crate::document_core::queries::contents_targets::ShownPages,
    ) -> Option<String> {
        let text = match command.content {
            ReferenceContent::Page => match self.page_of_found(pages, found) {
                0 => None,
                page => Some(page.to_string()),
            },
            ReferenceContent::Number => found.number.clone(),
            ReferenceContent::Text => found.text.clone(),
            ReferenceContent::Position => {
                let above = self.is_above(found, place, order);
                Some(if above { "위" } else { "아래" }.to_string())
            }
        };
        text.filter(|text| !text.is_empty())
    }

    /// Changes the text of the references until the page numbers stay the same. `only` is the field of one reference.
    fn refresh_references(&mut self, only: Option<u32>) -> ReferencesReport {
        let mut report = ReferencesReport {
            ok: true,
            ..ReferencesReport::default()
        };
        let mut changed = HashSet::new();
        for _ in 0..MAX_PASSES {
            let wanted = |reference: &ReferenceInfo| only.is_none_or(|id| reference.field_id == id);
            let places = self.write_references(wanted, &mut report, &mut changed);
            if places.is_empty() {
                break;
            }
            self.settle_references(&places);
        }
        report.changed = changed.len();
        report
    }

    /// Gives the wanted references the numbers of now, before their lines and the pages are made. A page number is
    /// correct only after that.
    pub(super) fn write_references_before_layout(
        &mut self,
        wanted: impl Fn(&BookmarkPlace) -> bool,
    ) {
        let (mut report, mut changed) = (ReferencesReport::default(), HashSet::new());
        self.write_references(|info| wanted(&info.place), &mut report, &mut changed);
    }

    /// Gives the places of the paragraphs with another text now. Their lines are still the old ones.
    fn write_references(
        &mut self,
        wanted: impl Fn(&ReferenceInfo) -> bool,
        report: &mut ReferencesReport,
        changed: &mut HashSet<u32>,
    ) -> Vec<BookmarkPlace> {
        let mut references = self.collect_references();
        references.retain(|reference| wanted(&reference.info));
        let targets = self.find_wanted(
            references
                .iter()
                .filter_map(|reference| reference.command.as_ref().and_then(Wanted::of)),
        );
        let pages = self.shown_pages();
        report.total = references.len();
        report.unresolved.clear();
        let mut edits = Vec::new();
        for mut reference in references {
            let command = reference.command.take();
            let found = command
                .as_ref()
                .and_then(Wanted::of)
                .and_then(|wanted| targets.get(&wanted));
            reference.info.found = found.is_some();
            let text = command.zip(found).and_then(|(command, found)| {
                self.text_of(
                    &command,
                    found,
                    &reference.info.place,
                    reference.order,
                    &pages,
                )
            });
            match text {
                Some(text) if text != reference.info.text => edits.push((reference.info, text)),
                Some(_) => {}
                None => report.unresolved.push(reference.info),
            }
        }
        let mut places = Vec::new();
        // From the last to the first, so that the positions in a paragraph stay correct.
        for (reference, text) in edits.iter().rev() {
            let Ok((list, index)) = self.bookmark_list_mut(&reference.place) else {
                continue;
            };
            let paragraph = &mut list[index];
            let count = reference.end - reference.start;
            paragraph.replace_field_text(reference.start, count, text, Some(reference.control));
            paragraph.invalidate_layout_inputs();
            self.report_reference(&reference.place, reference.field_id);
            changed.insert(reference.field_id);
            places.push(reference.place.clone());
        }
        places
    }

    fn report_reference(&mut self, place: &BookmarkPlace, field_id: u32) {
        self.event_log.push(DocumentEvent::HyperlinkChanged {
            section: place.section,
            para: place.para,
            cell_path: place.cell_path.clone(),
            field_id,
        });
    }

    /// Calculates the lines of the changed paragraphs and the pages again.
    fn settle_references(&mut self, places: &[BookmarkPlace]) {
        let mut lists: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for place in places {
            let mut list = place.clone();
            let header = place.header_footer;
            if let Some(header) = header {
                // The paragraphs of a master page keep their lines.
                let Ok((host, path)) = self.header_footer_path(place, header) else {
                    self.bookmark_edited(place, place.para);
                    continue;
                };
                list = BookmarkPlace {
                    section: place.section,
                    para: host,
                    cell_path: path,
                    header_footer: None,
                };
            }
            let index = match list.cell_path.last_mut() {
                Some(entry) => std::mem::take(&mut entry.2),
                None => std::mem::take(&mut list.para),
            };
            let key = (list.section, list.para, list.cell_path);
            lists.entry(key).or_default().push(index);
        }
        for ((section, para, cell_path), mut changed) in lists {
            changed.sort_unstable();
            changed.dedup();
            let place = BookmarkPlace {
                section,
                para,
                cell_path,
                header_footer: None,
            };
            self.settle_paragraphs(&place, changed[0], &changed, None);
        }
    }
}

fn invalid(message: &str) -> HwpError {
    HwpError::InvalidField(message.into())
}

/// A link to a heading or an object (`?#number;0;kind;0;`) or to a bookmark (`?name;0;0;0;`). The `uri` of a link has no
/// kind, so it can name each of the two.
fn link_targets(command: &str) -> Vec<Wanted> {
    use crate::model::hyperlink::{command_bookmark, command_object_id};
    match command_object_id(command) {
        Some(id) => match command.split(';').nth(2) {
            Some("1") => vec![Wanted::Paragraph(id)],
            Some("2" | "3" | "4") => vec![Wanted::Object(id)],
            _ => vec![Wanted::Paragraph(id), Wanted::Object(id)],
        },
        None => command_bookmark(command)
            .map(Wanted::Bookmark)
            .into_iter()
            .collect(),
    }
}

fn characters(paragraph: &Paragraph, start: usize, end: usize) -> String {
    let count = end.saturating_sub(start);
    paragraph.text.chars().skip(start).take(count).collect()
}

fn caption_of(control: &Control) -> Option<&Caption> {
    match control {
        Control::Table(table) => table.caption.as_ref(),
        Control::Picture(picture) => picture.caption.as_ref(),
        Control::Equation(equation) => equation.caption.as_ref(),
        Control::Shape(shape) => DocumentCore::shape_caption_ref(shape),
        _ => None,
    }
}

/// The number of a caption or a note without the signs around it.
fn number_in(paragraphs: &[Paragraph], wanted: impl Fn(AutoNumberType) -> bool) -> Option<String> {
    paragraphs
        .iter()
        .flat_map(|paragraph| &paragraph.controls)
        .find_map(|control| match control {
            Control::AutoNumber(number) if wanted(number.number_type) => {
                Some(crate::renderer::format_number(
                    number.assigned_number,
                    crate::renderer::NumberFormat::from_hwp_format(number.format),
                ))
            }
            _ => None,
        })
}

fn caption_number(caption: &Caption) -> Option<String> {
    number_in(&caption.paragraphs, |kind| {
        matches!(
            kind,
            AutoNumberType::Table | AutoNumberType::Picture | AutoNumberType::Equation
        )
    })
}

fn note_text(paragraphs: &[Paragraph]) -> String {
    let text = paragraphs.iter().map(line_text);
    let text = text.map(|text| text.trim().to_string());
    text.filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn describe(visit: &PlaceVisit, order: usize) -> Found {
    let paragraph = &visit.paragraphs[visit.para];
    let mut found = Found {
        order,
        place: visit.place.clone(),
        control: visit.control,
        offset: None,
        number: None,
        text: None,
    };
    let Some(index) = visit.control else {
        found.number = paragraph
            .numbering_marker
            .text()
            .map(|marker| marker.trim().to_string());
        found.text = Some(heading_text(paragraph));
        return found;
    };
    let position = || paragraph.control_text_positions().get(index).copied();
    match &paragraph.controls[index] {
        Control::Footnote(note) => {
            let own = number_in(&note.paragraphs, |kind| kind == AutoNumberType::Footnote);
            found.number = own.or_else(|| Some(note.number.to_string()));
            found.offset = position();
        }
        Control::Endnote(note) => {
            let own = number_in(&note.paragraphs, |kind| kind == AutoNumberType::Endnote);
            found.number = own.or_else(|| Some(note.number.to_string()));
            found.offset = position();
        }
        control => match bookmark_name(control) {
            Some(name) => {
                let range = paragraph
                    .field_ranges
                    .iter()
                    .find(|range| range.control_idx == index);
                found.number = Some(name.clone());
                found.offset = range.map(|range| range.start_char_idx).or_else(position);
                // Only a bookmark for a block has text. For another one, Hancom's program shows the name.
                found.text = range
                    .map(|r| characters(paragraph, r.start_char_idx, r.end_char_idx))
                    .filter(|text| !text.is_empty())
                    .or_else(|| found.number.clone());
            }
            None => {
                let caption = caption_of(control);
                found.number = caption.and_then(caption_number);
                let text = caption.map(caption_text);
                found.text = text.filter(|text| !text.trim().is_empty());
            }
        },
    }
    found
}
