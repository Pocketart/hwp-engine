//! The long lists of font names of the text, one time for each change and not for each letter.
use super::{escape_xml, SvgBuffer};
use crate::renderer::pua_glyph::FontCoverage;
#[cfg(not(target_arch = "wasm32"))]
use crate::renderer::pua_glyph::ReadFont;
use std::cell::RefCell;
use std::collections::HashMap;
#[cfg(not(target_arch = "wasm32"))]
use std::collections::HashSet;
use std::fmt::Write as _;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::Arc;

/// The fonts that a text can use, in their order.
pub(super) struct FontChain {
    pub(super) names: String,
    pub(super) escaped: String,
}

/// The list for each font name of the document, for the two weights.
#[derive(Default)]
pub(crate) struct FontChains([RefCell<HashMap<String, Arc<FontChain>>>; 2]);

impl FontChains {
    pub(super) fn get(&self, family: &str, bold: bool) -> Arc<FontChain> {
        let chains = &self.0[usize::from(bold)];
        if let Some(chain) = chains.borrow().get(family) {
            return Arc::clone(chain);
        }
        let names = if family.is_empty() {
            "sans-serif".to_owned()
        } else {
            crate::renderer::render_font_family_chain_for_weight(family, bold)
        };
        let chain = Arc::new(FontChain {
            escaped: escape_xml(&names).into_owned(),
            names,
        });
        chains
            .borrow_mut()
            .insert(family.to_owned(), Arc::clone(&chain));
        chain
    }
}

/// A font file that a text needs: its family, and if it must be bold and italic.
#[cfg(not(target_arch = "wasm32"))]
pub(super) type FontRequest = (String, bool, bool);

/// A font file that the painter found. `None` if the file is not a font.
#[cfg(not(target_arch = "wasm32"))]
pub(super) type FontFile = Option<ReadFont>;

/// Fonts of a document by name.
pub(crate) type FontBytes = HashMap<String, Arc<[u8]>>;

/// What the painter knows about fonts. The document keeps it for its next page.
#[derive(Default)]
pub(crate) struct KnownFonts {
    registered: Arc<FontCoverage>,
    embedded: FontBytes,
    /// The letters of the fonts that the host and the document supply.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) supplied: Arc<FontCoverage>,
    /// The same with the fonts of the computer that this page asked for.
    pub(crate) coverage: Arc<FontCoverage>,
    #[cfg(not(target_arch = "wasm32"))]
    paths: Vec<PathBuf>,
    /// The fonts that this page asked for.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) requests: HashSet<FontRequest>,
    /// The result of each search for a font file, for all pages.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) files: HashMap<FontRequest, Option<FontFile>>,
    pub(super) chains: FontChains,
}

impl KnownFonts {
    fn new(registered: &Arc<FontCoverage>, embedded: &FontBytes) -> Self {
        let mut coverage = Arc::clone(registered);
        for (family, bytes) in embedded {
            let _ = Arc::make_mut(&mut coverage).register(family, bytes, 0);
        }
        Self {
            registered: Arc::clone(registered),
            embedded: embedded.clone(),
            #[cfg(not(target_arch = "wasm32"))]
            supplied: Arc::clone(&coverage),
            coverage,
            ..Self::default()
        }
    }

    /// The same fonts for the next page, or new ones if the host, the document or the caller has other fonts now.
    pub(crate) fn for_page(
        self,
        registered: &Arc<FontCoverage>,
        embedded: &FontBytes,
        #[cfg(not(target_arch = "wasm32"))] paths: &[PathBuf],
    ) -> Self {
        let same = Arc::ptr_eq(&self.registered, registered)
            && self.embedded.len() == embedded.len()
            && self.embedded.iter().all(|(family, bytes)| {
                let other = embedded.get(family);
                other.is_some_and(|other| Arc::ptr_eq(bytes, other))
            });
        #[cfg(not(target_arch = "wasm32"))]
        let same = same && self.paths == paths;
        if same {
            // A page looks the same alone and after other pages, so it starts without the fonts of their texts.
            #[cfg(not(target_arch = "wasm32"))]
            return Self {
                coverage: Arc::clone(&self.supplied),
                requests: HashSet::new(),
                ..self
            };
            #[cfg(target_arch = "wasm32")]
            return self;
        }
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            paths: paths.to_vec(),
            ..Self::new(registered, embedded)
        }
    }
}

const END: &str = "</g>\n";

/// The last group of text elements. A text with the same fonts that follows it goes into the same group.
#[derive(Default)]
pub(super) struct FontGroup {
    fonts: String,
    end: usize,
}

impl FontGroup {
    /// Opens the group of `fonts`, or the last one again. `close` must follow the element.
    pub(super) fn element<'a>(&mut self, out: &'a mut SvgBuffer, fonts: &str) -> &'a mut SvgBuffer {
        if self.end == out.len() && self.fonts == fonts {
            out.truncate(self.end - END.len());
        } else {
            // A full buffer keeps its error, and the end of the page returns it.
            let _ = writeln!(out, "<g font-family=\"{fonts}\">");
            self.fonts.clear();
            self.fonts.push_str(fonts);
        }
        out
    }

    pub(super) fn close(&mut self, out: &mut SvgBuffer) {
        out.push_str(END);
        self.end = out.len();
    }
}
