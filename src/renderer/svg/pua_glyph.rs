//! 실제 공급 face가 있는 경우에만 호환 PUA 글리프를 선택한다.
use super::SvgRenderer;
#[cfg(not(target_arch = "wasm32"))]
use crate::renderer::pua_glyph::FontCoverage;
use crate::renderer::TextStyle;
use std::borrow::Cow;

impl SvgRenderer {
    pub(super) fn prepare_pua_glyphs(&mut self, text: &str, style: &TextStyle) {
        if !style.italic && !crate::renderer::contains_old_hangul_jamo(text) {
            return;
        }
        let bold = style.is_visually_bold();
        let chain = self.fonts.chains.get(&style.font_family, bold);
        #[cfg(not(target_arch = "wasm32"))]
        self.read_faces_for(text, style, &chain.names);
        if self.font_embed_mode != super::FontEmbedMode::None {
            for (_, cluster) in crate::renderer::layout::split_into_clusters(text) {
                let glyph = display(&self.fonts.coverage, &cluster, style);
                if style.italic {
                    if let Some(face) = self.fonts.coverage.text_faces.select(
                        &chain.names,
                        &glyph,
                        style.is_visually_bold(),
                        true,
                    ) {
                        self.font_codepoints
                            .entry(face.family.clone())
                            .or_default()
                            .extend(glyph.chars());
                        if face.slanted {
                            self.font_italic_styles
                                .insert((face.family, style.is_visually_bold()));
                        }
                    }
                }
                if let Some(ch) = self.fonts.coverage.glyph(&style.font_family, &cluster) {
                    for family in style.font_family.split(',').map(str::trim) {
                        self.font_codepoints
                            .entry(family.to_owned())
                            .or_default()
                            .insert(ch);
                    }
                }
            }
        }
    }

    /// Reads the fonts of the computer that `text` needs, until one of them has all its letters. The order of the
    /// texts has no effect: each text asks for the same fonts, also when another text has read some of them.
    #[cfg(not(target_arch = "wasm32"))]
    fn read_faces_for(&mut self, text: &str, style: &TextStyle, chain: &str) {
        let bold = style.is_visually_bold();
        // The names have the quotation marks of CSS, so a name finds only the free font that replaces a gothic font.
        // The page thus names the fonts of the document, and not those of this computer.
        let members = crate::renderer::internal_font_family_members(chain);
        for (index, family) in members.iter().copied().enumerate() {
            // True if this family, or one before it, has an italic face for the text.
            let found_in = |coverage: &FontCoverage| {
                let face = coverage.text_faces.select(chain, text, bold, true);
                face.is_some_and(|face| {
                    let mut known = members[..=index].iter();
                    known.any(|name| name.trim_matches(['\'', '"']).to_lowercase() == face.family)
                })
            };
            if style.italic {
                if found_in(&self.fonts.supplied) {
                    break;
                }
            } else if self.fonts.coverage.has_style(family, bold, false) {
                break;
            }
            let request = (family.to_owned(), bold, style.italic);
            if self.fonts.requests.insert(request.clone()) {
                let file = self.fonts.files.entry(request).or_insert_with(|| {
                    font_file(family, &self.font_paths, bold, style.italic)
                        .map(|bytes| self.fonts.supplied.read(&bytes, 0))
                });
                if let Some(font) = file {
                    std::sync::Arc::make_mut(&mut self.fonts.coverage).add(family, font.as_ref());
                }
            }
            if !style.italic || found_in(&self.fonts.coverage) {
                break;
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn font_file(
    family: &str,
    paths: &[std::path::PathBuf],
    bold: bool,
    italic: bool,
) -> Option<Vec<u8>> {
    let italic_file = italic.then(|| {
        let families = [family.to_owned()];
        super::system_fonts::italic_family_file(paths, &families, bold, &Default::default())
    });
    let file = italic_file.flatten().or_else(|| {
        super::find_font_file(&super::plan_svg_font_file_lookup(family, paths, bold))
    })?;
    let size = file.metadata().ok()?.len();
    (1..=32 * 1024 * 1024)
        .contains(&size)
        .then(|| std::fs::read(file).ok())
        .flatten()
}

pub(super) fn display<'a>(
    coverage: &crate::renderer::pua_glyph::FontCoverage,
    text: &'a str,
    style: &TextStyle,
) -> Cow<'a, str> {
    coverage
        .glyph(&style.font_family, text)
        .map_or(Cow::Borrowed(text), |ch| Cow::Owned(ch.to_string()))
}
