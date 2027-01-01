//! The commands of the table of contents and of its links, as Hancom's program writes them.

use crate::model::control::{Field, FieldType, Parameter, ParameterList};
use crate::model::hyperlink::command_object_id;
use crate::parser::tags;

/// The bits of `ContentsMake`.
pub mod make {
    pub const HEADINGS: u32 = 1;
    pub const TABLES: u32 = 2;
    pub const PICTURES: u32 = 4;
    pub const EQUATIONS: u32 = 8;
    pub const BY_OUTLINE: u32 = 16;
    pub const BY_STYLE: u32 = 32;
    pub const BY_TITLE_MARK: u32 = 64;
}

/// `ContentsLeader` of the dialog of Hancom's program.
pub const DEFAULT_LEADER: u8 = 3;
const PREFIX: &str = "TableOfContents:set:";

/// What a table of contents collects, and how it shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentsCommand {
    pub make: u32,
    /// The names of the styles to collect.
    pub styles: Vec<String>,
    /// The number of outline levels, from 1.
    pub levels: u8,
    pub auto_tab_right: bool,
    pub leader: u8,
    pub links: bool,
}

impl ContentsCommand {
    /// Reads the command of a field. `None` if it has another form.
    pub fn parse(command: &str) -> Option<Self> {
        let rest = command.strip_prefix(PREFIX)?;
        let mut rest = &rest[rest.find(':')? + 1..];
        let mut out = Self {
            make: 0,
            styles: Vec::new(),
            levels: 3,
            auto_tab_right: false,
            leader: DEFAULT_LEADER,
            links: false,
        };
        let mut has_make = false;
        loop {
            rest = rest.trim_start_matches(' ');
            if rest.is_empty() {
                return has_make.then_some(out);
            }
            let (key, after) = rest.split_once(':')?;
            let (kind, after) = after.split_once(':')?;
            let value;
            if kind == "wstring" {
                let (length, text) = after.split_once(':')?;
                let end = utf16_end(text, length.parse().ok()?)?;
                (value, rest) = text.split_at(end);
            } else {
                let end = after.find(' ').unwrap_or(after.len());
                (value, rest) = after.split_at(end);
            }
            match key {
                "ContentsMake" => {
                    out.make = value.parse().ok()?;
                    has_make = true;
                }
                "ContentsStyles" => {
                    out.styles = value
                        .split(';')
                        .filter(|name| !name.is_empty())
                        .map(str::to_string)
                        .collect();
                }
                "ContentsLevel" => out.levels = value.parse::<u8>().ok()?.saturating_add(1),
                "ContentsAutoTabRight" => out.auto_tab_right = value != "0",
                "ContentsLeader" => out.leader = value.parse().ok()?,
                "ContentsHyperlink" => out.links = value != "0",
                _ => {}
            }
        }
    }

    pub fn format(&self) -> String {
        let styles: String = self.styles.iter().map(|name| format!("{name};")).collect();
        let items = format!(
            "ContentsMake:uint:{} ContentsStyles:wstring:{}:{} ContentsLevel:int:{} \
             ContentsAutoTabRight:int:{} ContentsLeader:int:{} ContentsHyperlink:bool:{}  ",
            self.make,
            styles.encode_utf16().count(),
            styles,
            self.levels.saturating_sub(1),
            u8::from(self.auto_tab_right),
            self.leader,
            u8::from(self.links),
        );
        // The length does not count the last space.
        format!("{PREFIX}{}:{items}", items.encode_utf16().count() - 1)
    }

    pub fn has(&self, bit: u32) -> bool {
        self.make & bit != 0
    }
}

fn utf16_end(text: &str, units: usize) -> Option<usize> {
    let mut left = units;
    for (at, ch) in text.char_indices() {
        if left == 0 {
            return Some(at);
        }
        left = left.checked_sub(ch.len_utf16())?;
    }
    (left == 0).then_some(text.len())
}

/// The kind of object that a link of a table of contents goes to: the number in the command and the name in HWPX.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    Outline,
    Table,
    Picture,
    Equation,
}

impl LinkKind {
    fn code(self) -> u8 {
        match self {
            Self::Outline => 1,
            Self::Table => 2,
            Self::Picture => 3,
            Self::Equation => 4,
        }
    }
}

/// The command of a link to a heading or an object: `?#<number>;<kind>...`.
pub fn object_link_command(id: u32, kind: LinkKind) -> String {
    format!("?#{id};0;{};0;", kind.code())
}

fn integer(name: &str, value: i64) -> Parameter {
    Parameter::Integer {
        name: Some(name.into()),
        value,
    }
}

fn text(name: &str, value: &str) -> Parameter {
    Parameter::String {
        name: Some(name.into()),
        value: value.into(),
        preserve_space: value.trim() != value,
    }
}

fn list(items: Vec<Parameter>) -> ParameterList {
    ParameterList {
        name: Some(String::new()),
        items,
    }
}

/// The parameters that Hancom's program writes in HWPX for a command that has them all. `None` for other fields.
pub fn parameters_of(field: &Field) -> Option<ParameterList> {
    match field.field_type {
        FieldType::TableOfContents => Some(list(vec![
            integer("Prop", i64::from(field.extra_properties)),
            text("Command", &field.command),
        ])),
        FieldType::Hyperlink => {
            command_object_id(&field.command)?;
            let mut parts = field.command.split(';').skip(2);
            let target = match parts.next()? {
                "1" => "HWPHYPERLINK_TARGET_OUTLINE",
                "2" => "HWPHYPERLINK_TARGET_TABLE",
                "3" => "HWPHYPERLINK_TARGET_FIGURE",
                "4" => "HWPHYPERLINK_TARGET_EQUATION",
                _ => return None,
            };
            Some(list(vec![
                integer("Prop", i64::from(field.extra_properties)),
                text("Command", &field.command),
                text("Category", "HWPHYPERLINK_TYPE_HWP"),
                text("TargetType", target),
                text("DocOpenType", "HWPHYPERLINK_JUMP_CURRENTTAB"),
            ]))
        }
        _ => None,
    }
}

/// A new field of a table of contents. `extra_properties` 8 is the value in the files of Hancom's program.
pub fn contents_field(command: &ContentsCommand, field_id: u32) -> Field {
    Field {
        field_type: FieldType::TableOfContents,
        command: command.format(),
        properties: 1,
        extra_properties: 8,
        field_id,
        ctrl_id: tags::FIELD_TOC,
        instance_id: Some(tags::FIELD_TOC),
        ..Default::default()
    }
}

/// A new link from a line of a table of contents to its heading or object.
pub fn contents_link(id: u32, kind: LinkKind, field_id: u32) -> Field {
    Field {
        field_type: FieldType::Hyperlink,
        command: object_link_command(id, kind),
        properties: 1 << 15,
        field_id,
        ctrl_id: tags::FIELD_HYPERLINK,
        instance_id: Some(tags::FIELD_HYPERLINK),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The commands that Hancom's program wrote.
    #[test]
    fn commands_of_a_table_of_contents_stay_the_same() {
        for command in [
            "TableOfContents:set:140:ContentsMake:uint:31 ContentsStyles:wstring:0: ContentsLevel:int:2 ContentsAutoTabRight:int:0 ContentsLeader:int:3 ContentsHyperlink:bool:1  ",
            "TableOfContents:set:149:ContentsMake:uint:39 ContentsStyles:wstring:9:장;절;1;1); ContentsLevel:int:2 ContentsAutoTabRight:int:0 ContentsLeader:int:3 ContentsHyperlink:bool:0  ",
            "TableOfContents:set:164:ContentsMake:uint:49 ContentsStyles:wstring:23:개요 1;개요 2;개요 3;모음갑;모음을; ContentsLevel:int:2 ContentsAutoTabRight:int:0 ContentsLeader:int:3 ContentsHyperlink:bool:0  ",
        ] {
            let parsed = ContentsCommand::parse(command).unwrap();
            assert_eq!(parsed.format(), command);
            assert_eq!(parsed.levels, 3);
        }
        assert_eq!(ContentsCommand::parse("TableOfContents:set:3:x"), None);
    }

    #[test]
    fn links_name_the_object_and_its_kind() {
        let command = object_link_command(56578383, LinkKind::Outline);
        assert_eq!(command, "?#56578383;0;1;0;");
        assert_eq!(command_object_id(&command), Some(56578383));
        assert_eq!(command_object_id("?name;0;0;0;"), None);
    }
}
