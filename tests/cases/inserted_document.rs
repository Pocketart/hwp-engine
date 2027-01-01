//! `문서 끼워 넣기`. Hancom's program (HWP for Mac 12.30.0) put the same documents into the same ones, and this engine makes
//! the same text with the same look.
#![cfg(not(target_arch = "wasm32"))]
use rhwp::wasm_api::HwpDocument;
use serde_json::{json, Value};

mod everything_in {
    include!("../common/everything_in.rs");
}
use everything_in::{difference, everything};

fn file(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "tests/fixtures/functions/insert-document-{name}.hwpx"
    ))
    .unwrap()
}

fn open(name: &str) -> HwpDocument {
    HwpDocument::from_bytes(&file(name)).unwrap()
}

fn insert(doc: &mut HwpDocument, place: Value, offset: usize, keep: &str, part: &[u8]) -> Value {
    let command = json!({"place": place, "offset": offset, "keep": keep});
    let command = serde_json::from_value(command).unwrap();
    serde_json::from_str(&doc.insert_document_native(&command, part).unwrap()).unwrap()
}

/// Hancom's program drops the comments. This engine keeps them.
fn without_comments(lines: Vec<String>) -> Vec<String> {
    let mut comment = None;
    let mut kept = Vec::new();
    for line in lines {
        let depth = line.len() - line.trim_start().len();
        if comment.is_some_and(|comment| depth > comment) {
            continue;
        }
        comment = line.trim_start().starts_with("field Memo").then_some(depth);
        if comment.is_none() && !line.trim_start().starts_with("comment shows") {
            kept.push(line.replace("{comment}", ""));
        }
    }
    kept
}

/// The same place, options and files as in Hancom's program.
const MADE_THERE: [(&str, &str, usize, usize, &str, &str); 18] = [
    ("simple-into", "simple", 0, 3, "nothing", "simple-nothing"),
    ("simple-into", "simple", 0, 3, "letters", "simple-letters"),
    (
        "simple-into",
        "simple",
        0,
        3,
        "paragraphs",
        "simple-paragraphs",
    ),
    ("simple-into", "simple", 0, 3, "styles", "simple-styles"),
    ("simple-into", "simple", 0, 3, "pages", "simple-pages"),
    ("into", "part", 1, 0, "nothing", "nothing"),
    ("into", "part", 1, 0, "letters", "letters"),
    ("into", "part", 1, 0, "paragraphs", "paragraphs"),
    ("into", "part", 1, 0, "styles", "styles"),
    ("into", "part", 1, 0, "pages", "pages"),
    ("into", "part", 0, 3, "nothing", "nothing-in-text"),
    ("into", "part", 0, 3, "styles", "styles-in-text"),
    ("into", "part", 2, 7, "styles", "styles-at-end"),
    (
        "numbers-into",
        "numbers",
        3,
        5,
        "nothing",
        "numbers-nothing",
    ),
    (
        "numbers-into",
        "numbers",
        3,
        5,
        "paragraphs",
        "numbers-paragraphs",
    ),
    ("numbers-into", "numbers", 3, 5, "styles", "numbers-styles"),
    ("numbers-into", "numbers", 3, 5, "pages", "numbers-pages"),
    ("cell-into", "part", 1, 0, "styles", "in-cell"),
];

/// The differences from Hancom's program are all here:
///
/// - The first line keeps its letters if the text keeps them, also in the paragraph of the caret.
/// - The text after the last line keeps its letters.
/// - After new sections, the rest of the document has a section with its own page and its own header. Hancom's program puts
///   it into the last new section.
/// - In a cell, no settings of a section stay. Hancom's program keeps them there, where they do nothing.
/// - With `pages`, no empty page stays before the new part and after it.
#[test]
fn the_text_has_the_look_that_hancoms_program_gives_it() {
    let mut differences = serde_json::Map::new();
    for (into, part, para, offset, keep, made) in MADE_THERE {
        let mut doc = open(into);
        let mut place = json!({"section": 0, "para": para});
        if made == "in-cell" {
            place["cellPath"] = json!([[0, 5, 0]]);
        }
        insert(&mut doc, place, offset, keep, &file(part));
        let mut theirs = without_comments(everything(open(made).document()));
        if matches!(made, "pages" | "styles-in-text" | "in-cell") {
            // Here the text has the same look without the style that the other files have.
            for line in theirs
                .iter_mut()
                .filter(|line| line.contains("1300") || line.contains("부분의 머리말"))
            {
                *line = line.replace("[바탕글]", "[바탕글 사본1]");
            }
        }
        let ours = without_comments(everything(doc.document()));
        differences.insert(made.into(), difference(&theirs, &ours));
    }
    let path = "tests/fixtures/functions/insert-document-differences.json";
    let differences = Value::Object(differences);
    if std::env::var("DUMP").is_ok() {
        std::fs::write(
            path,
            serde_json::to_string_pretty(&differences).unwrap() + "\n",
        )
        .unwrap();
    }
    let known: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(differences, known);
}
