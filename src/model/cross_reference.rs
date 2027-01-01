//! The field of a cross reference (`%xrf` in HWP, `CROSSREF` in HWPX), in the form that Hancom's program writes.
//!
//! The command is `?<target>;<kind>;<shown>;<link>;<open>;`. The target is `#` and the number of the object, or the
//! name of a bookmark. A text before `?` is the path of another file.

use super::control::{Field, FieldType, Parameter, ParameterList};
use crate::parser::tags;

/// What a reference names. The order is the number in the command.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "camelCase")]
pub enum ReferenceKind {
    Table,
    Picture,
    Equation,
    Footnote,
    Endnote,
    Heading,
    Bookmark,
}

const KINDS: [(ReferenceKind, &str); 7] = [
    (ReferenceKind::Table, "TARGET_TABLE"),
    (ReferenceKind::Picture, "TARGET_PICTURE"),
    (ReferenceKind::Equation, "TARGET_EQUATION"),
    (ReferenceKind::Footnote, "TARGET_FOOTNOTE"),
    (ReferenceKind::Endnote, "TARGET_ENDNOTE"),
    (ReferenceKind::Heading, "TARGET_OUTLINE"),
    (ReferenceKind::Bookmark, "TARGET_BOOKMARK"),
];

/// What a reference shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReferenceContent {
    Page,
    /// The number of the target, or the name of a bookmark.
    Number,
    Text,
    /// Above or below.
    Position,
}

impl ReferenceKind {
    /// What a reference to this can show. The order is the number in the command. A note has no text to show, so the
    /// position of a footnote has the number that is the text of other targets.
    pub fn contents(self) -> &'static [ReferenceContent] {
        use ReferenceContent::{Number, Page, Position, Text};
        match self {
            Self::Footnote => &[Page, Number, Position],
            Self::Endnote => &[Page, Number],
            _ => &[Page, Number, Text, Position],
        }
    }

    fn number_of(self, content: ReferenceContent) -> Option<usize> {
        self.contents().iter().position(|own| *own == content)
    }
}

/// The names in HWPX for the numbers in the command.
const CONTENT_NAMES: [&str; 4] = [
    "OBJECT_TYPE_PAGE",
    "OBJECT_TYPE_NUMBER",
    "OBJECT_TYPE_CONTENTS",
    "OBJECT_TYPE_UPDOWNPOS",
];

const OPEN: [&str; 3] = [
    "HWPHYPERLINK_JUMP_CURRENTTAB",
    "HWPHYPERLINK_JUMP_NEWTAB",
    "HWPHYPERLINK_JUMP_NEWWINDOW",
];

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ReferenceKey {
    /// The number of a paragraph, an object or a note.
    Id(u32),
    Bookmark(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceCommand {
    /// The path of another file. It is empty for this document.
    pub file: String,
    pub key: ReferenceKey,
    pub kind: ReferenceKind,
    pub content: ReferenceContent,
    pub link: bool,
    /// 0 opens in the same tab, 1 in a new tab, 2 in a new window.
    pub open: u8,
}

impl ReferenceCommand {
    pub fn new(
        key: ReferenceKey,
        kind: ReferenceKind,
        content: ReferenceContent,
        link: bool,
    ) -> Self {
        Self {
            file: String::new(),
            key,
            kind,
            content,
            link,
            open: 0,
        }
    }

    /// Reads a command. `None` if it has another form, so that its field stays as it is.
    pub fn parse(command: &str) -> Option<Self> {
        let end = address_end(command)?;
        let mut numbers = command[end + 1..]
            .split(';')
            .map(|part| part.parse::<usize>());
        let mut next = || numbers.next()?.ok();
        let kind = KINDS.get(next()?)?.0;
        let content = *kind.contents().get(next()?)?;
        let link = next()? != 0;
        let open = u8::try_from(next()?).ok()?;
        let question = question_mark(&command[..end])?;
        let target = unescape(&command[question + 1..end]);
        let key = if kind == ReferenceKind::Bookmark {
            ReferenceKey::Bookmark(target)
        } else {
            ReferenceKey::Id(target.strip_prefix('#')?.parse().ok()?)
        };
        Some(Self {
            file: unescape(&command[..question]),
            key,
            kind,
            content,
            link,
            open,
        })
    }

    pub fn format(&self) -> String {
        let number = |found: Option<usize>| found.unwrap_or(0);
        format!(
            "{};{};{};{};{};",
            self.path(),
            number(KINDS.iter().position(|(kind, _)| *kind == self.kind)),
            number(self.kind.number_of(self.content)),
            u8::from(self.link),
            self.open
        )
    }

    /// The part before the first semicolon.
    fn path(&self) -> String {
        let target = match &self.key {
            ReferenceKey::Id(id) => format!("#{id}"),
            ReferenceKey::Bookmark(name) => escape(name),
        };
        format!("{}?{target}", escape(&self.file))
    }
}

/// The command of a reference or of a link in this document (`?#number;…` or `?name;…`) with another target. `None` if
/// the command names something else, or if its target stays.
pub fn command_with_target(
    command: &str,
    new: impl FnOnce(&ReferenceKey) -> Option<ReferenceKey>,
) -> Option<String> {
    let target = command.strip_prefix('?')?;
    let end = address_end(target).unwrap_or(target.len());
    let name = unescape(&target[..end]);
    let number = name.strip_prefix('#').and_then(|id| id.parse().ok());
    let key = number.map_or(ReferenceKey::Bookmark(name), ReferenceKey::Id);
    let target_text = match new(&key)? {
        ReferenceKey::Id(id) => format!("#{id}"),
        ReferenceKey::Bookmark(name) => escape(&name),
    };
    Some(format!("?{target_text}{}", &target[end..]))
}

/// The first semicolon without a backslash before it.
fn address_end(command: &str) -> Option<usize> {
    find_plain(command, ';')
}

fn question_mark(address: &str) -> Option<usize> {
    find_plain(address, '?')
}

fn find_plain(text: &str, wanted: char) -> Option<usize> {
    let mut escaped = false;
    text.char_indices().find_map(|(at, ch)| {
        let found = !escaped && ch == wanted;
        escaped = !escaped && ch == '\\';
        found.then_some(at)
    })
}

/// The same characters as in the command of a link to a bookmark.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(ch, '\\' | ':' | ';') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        out.extend(if ch == '\\' { chars.next() } else { Some(ch) });
    }
    out
}

/// The parameters that Hancom's program writes in HWPX for a cross reference. `Fiexde` is its own spelling.
pub fn parameters_of(field: &Field) -> Option<ParameterList> {
    if field.field_type != FieldType::CrossRef {
        return None;
    }
    let command = ReferenceCommand::parse(&field.command)?;
    let name = |name: &str| Some(name.to_string());
    let text = |key: &str, value: &str| Parameter::String {
        name: name(key),
        value: value.to_string(),
        preserve_space: value.trim() != value,
    };
    let boolean = |key: &str, value: bool, lexical: &str| Parameter::Boolean {
        name: name(key),
        value,
        lexical: Some(lexical.to_string()),
    };
    let link = if command.link { "true" } else { "false" };
    let kind = KINDS.iter().find(|(kind, _)| *kind == command.kind)?.1;
    let content = CONTENT_NAMES.get(command.kind.number_of(command.content)?)?;
    let end = address_end(&field.command)?;
    Some(ParameterList {
        name: Some(String::new()),
        items: vec![
            boolean("Fiexde", true, "1"),
            Parameter::Integer {
                name: name("Prop"),
                value: i64::from(field.extra_properties),
            },
            text("Command", &field.command),
            text("RefPath", &field.command[..=end]),
            text("RefType", kind),
            text("RefContentType", content),
            boolean("RefHyperLink", command.link, link),
            text("RefOpenType", OPEN.get(usize::from(command.open))?),
        ],
    })
}

/// The property bit that each cross reference of Hancom's program has in HWP.
pub const PROPERTY: u32 = 2;

pub fn reference_field(command: &ReferenceCommand, field_id: u32) -> Field {
    Field {
        field_type: FieldType::CrossRef,
        command: command.format(),
        properties: PROPERTY,
        field_id,
        ctrl_id: tags::FIELD_CROSSREF,
        instance_id: Some(tags::FIELD_CROSSREF),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Commands from documents of Hancom's program.
    #[test]
    fn commands_of_cross_references_stay_the_same() {
        for command in [
            "?#56578352;5;0;0;0;",
            "?#1153878366;4;1;0;0;",
            "?#1288245423;3;2;0;0;",
            "? 공통적용사항 등;6;0;1;0;",
            "?1. 조사 개요;6;0;0;0;",
            "?가\\:나\\;다;6;1;1;0;",
            "C\\:\\\\Readme.hwp?#204399566;1;2;1;2;",
        ] {
            assert_eq!(ReferenceCommand::parse(command).unwrap().format(), command);
        }
        let reference = ReferenceCommand::parse("?가\\:나\\;다;6;1;1;0;").unwrap();
        assert_eq!(reference.key, ReferenceKey::Bookmark("가:나;다".into()));
        let above = ReferenceCommand::parse("?#1288245423;3;2;0;0;").unwrap();
        assert_eq!(above.content, ReferenceContent::Position);
        for other in [
            "",
            "?#1",
            "?#x;0;0;0;0;",
            "?#1;9;0;0;0;",
            "?#1;3;3;0;0;",
            "?#1;4;2;0;0;",
            "#1;0;0;0;0;",
        ] {
            assert_eq!(ReferenceCommand::parse(other), None, "{other}");
        }
    }

    #[test]
    fn a_command_keeps_its_form_when_its_target_changes() {
        let change = |command: &str| {
            command_with_target(command, |key| {
                Some(match key {
                    ReferenceKey::Id(7) => ReferenceKey::Id(70),
                    ReferenceKey::Bookmark(name) if name == "a;b" => {
                        ReferenceKey::Bookmark("a;b (2)".into())
                    }
                    _ => return None,
                })
            })
        };
        assert_eq!(change("?#7;5;0;1;2;").as_deref(), Some("?#70;5;0;1;2;"));
        assert_eq!(change("?#7;0;1;0;").as_deref(), Some("?#70;0;1;0;"));
        assert_eq!(
            change("?a\\;b;0;0;0;").as_deref(),
            Some("?a\\;b (2);0;0;0;")
        );
        for other in [
            "?#8;5;0;1;2;",
            "?a;6;0;0;0;",
            "C\\:\\\\a.hwp?#7;5;0;0;0;",
            "",
        ] {
            assert_eq!(change(other), None, "{other}");
        }
    }

    #[test]
    fn the_parameters_are_those_of_hancom() {
        let command = ReferenceCommand::new(
            ReferenceKey::Id(56578352),
            ReferenceKind::Heading,
            ReferenceContent::Page,
            false,
        );
        let list = parameters_of(&reference_field(&command, 1)).unwrap();
        let mut xml = String::new();
        for item in &list.items {
            match item {
                Parameter::Boolean { name, lexical, .. } => {
                    let value = lexical.as_deref().unwrap();
                    xml += &format!("{}={value} ", name.as_deref().unwrap());
                }
                Parameter::Integer { name, value } => {
                    xml += &format!("{}={value} ", name.as_deref().unwrap());
                }
                Parameter::String { name, value, .. } => {
                    xml += &format!("{}={value} ", name.as_deref().unwrap());
                }
                _ => {}
            }
        }
        assert_eq!(
            xml,
            "Fiexde=1 Prop=0 Command=?#56578352;5;0;0;0; RefPath=?#56578352; RefType=TARGET_OUTLINE \
             RefContentType=OBJECT_TYPE_PAGE RefHyperLink=false RefOpenType=HWPHYPERLINK_JUMP_CURRENTTAB "
        );
    }
}
