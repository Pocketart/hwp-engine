// The fonts of the texts of an SVG page.

/// The page with the font names on each text. The painter writes them one time for a group of texts.
pub fn with_fonts_on_each_text(svg: &str) -> String {
    const GROUP: &str = "<g font-family=\"";
    let mut out = String::with_capacity(svg.len() * 3);
    let mut rest = svg;
    while let Some(start) = rest.find(GROUP) {
        let group = &rest[start + "<g ".len()..];
        let (family, texts) = group.split_once(">\n").expect("the group opens");
        let (texts, after) = texts.split_once("</g>\n").expect("the group closes");
        out.push_str(&rest[..start]);
        for text in texts.split_inclusive("</text>\n") {
            let (place, attributes) = text.split_once(" font-size=").expect("a text has a size");
            out.extend([place, " ", family, " font-size=", attributes]);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}
