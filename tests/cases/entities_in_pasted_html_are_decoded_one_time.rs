//! Each entity in pasted HTML is decoded one time. All numbers and the usual names work.

use rhwp::DocumentCore;

fn text(doc: &DocumentCore) -> String {
    let paragraphs = &doc.document().sections[0].paragraphs;
    let texts: Vec<&str> = paragraphs.iter().map(|para| para.text.as_str()).collect();
    texts.join("\n")
}

fn blank() -> DocumentCore {
    let mut doc = DocumentCore::new_empty();
    doc.create_blank_document_native().unwrap();
    doc
}

fn pasted(html: &str) -> String {
    let mut doc = blank();
    doc.paste_html_native(0, 0, 0, html).unwrap();
    text(&doc)
}

#[test]
fn each_entity_is_decoded_one_time() {
    for (html, expected) in [
        ("a&amp;lt;b&amp;gt;z", "a&lt;b&gt;z"),
        ("a&amp;nbsp;z", "a&nbsp;z"),
        ("a&amp;amp;lt;z", "a&amp;lt;z"),
        ("a&amp;#60;z", "a&#60;z"),
        ("a&lt;b&gt;z", "a<b>z"),
        ("&middot; &hellip; &euro;", "· … €"),
        ("&#8364; &#x1F600; &#X20ac;", "€ 😀 €"),
        ("&quot;&apos;&#39;&#039;&Eacute;&eacute;", "\"'''Éé"),
        ("&#146;&#x96;", "’–"),
        ("a&nbsp;b&#160;c&#xA0;d&#xa0;e", "a b c d e"),
        (
            "a&#0;b&#xD800;c&#x110000;d&#99999999999;e",
            "a\u{fffd}b\u{fffd}c\u{fffd}d\u{fffd}e",
        ),
        ("a&#1;b&#x1f600;&#8;c", "ab😀c"),
        (
            "a&unknown;b &c; & d&#;e&#x;f&#12x;g",
            "a&unknown;b &c; & d&#;e&#x;f&#12x;g",
        ),
        ("a&lt b &amp", "a&lt b &amp"),
        ("가&amp;나&middot;다", "가&나·다"),
    ] {
        // Text without tags, a paragraph, a format and a table cell use different functions.
        assert_eq!(pasted(html), expected, "text {html}");
        assert_eq!(
            pasted(&format!("<p>{html}</p>")),
            expected,
            "paragraph {html}"
        );
        assert_eq!(pasted(&format!("<b>{html}</b>")), expected, "format {html}");
    }
}

#[test]
fn a_copy_as_html_and_a_paste_give_the_same_text() {
    let source = "&lt;b&gt; <i> &amp;amp; \"q\" 'a' &nbsp; & &#8364; &hellip; · … € 😀 R&D";
    let mut doc = blank();
    doc.insert_text_native(0, 0, 0, source).unwrap();
    let html = doc
        .export_selection_html_native(0, 0, 0, 0, source.chars().count())
        .unwrap();
    assert_eq!(pasted(&html), source);
}
