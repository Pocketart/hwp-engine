//! The fonts that each page asks for, kept until the content of the page changes.
//!
//! A Return moves the paragraphs behind it to other numbers and other heights, but most pages keep their content. So a
//! page is known by a digest of its content, not by its number.

use super::DocumentCore;
use crate::error::HwpError;
use crate::model::control::Control;
use crate::model::paragraph::Paragraph;
use crate::paint::used_fonts::UsedFonts;
use crate::paint::RenderProfile;
use crate::renderer::kept::{hash_debug, Fold};
use crate::renderer::layout::paragraph_content_digest;
use crate::renderer::native_pua_fonts::NativePuaFonts;
use crate::renderer::pagination::{
    ColumnContent, FootnoteSource, HeaderFooterRef, PageContent, PageItem,
};
use crate::renderer::style_resolver::ResolvedStyleSet;
use crate::renderer::supplemental_metrics::SupplementalMetricSnapshot;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Weak};

/// One store for the layout with browser widths and one for the layout without them.
#[derive(Default)]
pub(crate) struct KeptPageFonts([PageFonts; 2]);

#[derive(Default)]
struct PageFonts {
    styles: StyleDigests,
    pages: HashMap<u64, Arc<UsedFonts>>,
}

/// The styles that pages are made with. New ones at the end do not change a page that exists.
#[derive(Default)]
struct StyleDigests {
    /// A weak reference, so that another object cannot get the same address.
    widths: Weak<SupplementalMetricSnapshot>,
    programs: Arc<NativePuaFonts>,
    characters: Vec<u64>,
    paragraphs: Vec<u64>,
    others: u64,
}

fn digest(value: &impl std::fmt::Debug) -> u64 {
    let mut hasher = Fold::new();
    hash_debug(value, &mut hasher);
    hasher.finish()
}

impl StyleDigests {
    fn of(styles: &ResolvedStyleSet) -> Self {
        let mut others = Fold::new();
        hash_debug(&(&styles.numberings, &styles.bullets), &mut others);
        hash_debug(&styles.page_number_char_style_id, &mut others);
        (styles.hwp3_variant, styles.hangul2024_layout).hash(&mut others);
        Self {
            widths: (styles.supplemental_metrics.as_ref()).map_or_else(Weak::new, Arc::downgrade),
            programs: Arc::clone(&styles.native_pua_fonts),
            characters: styles.char_styles.iter().map(digest).collect(),
            paragraphs: styles.para_styles.iter().map(digest).collect(),
            others: others.finish(),
        }
    }

    fn only_adds_to(&self, before: &Self) -> bool {
        self.others == before.others
            && self.widths.ptr_eq(&before.widths)
            && (Arc::ptr_eq(&self.programs, &before.programs) || self.programs == before.programs)
            && self.characters.starts_with(&before.characters)
            && self.paragraphs.starts_with(&before.paragraphs)
    }
}

/// Digests of the paragraphs of one call. A table over many pages is read one time.
struct Contents<'a> {
    core: &'a DocumentCore,
    known: HashMap<(usize, usize), Option<u64>>,
}

impl Contents<'_> {
    /// None: the paragraph has too many tables for a digest.
    fn paragraph(&mut self, section: usize, index: usize) -> Option<u64> {
        let core = self.core;
        *self.known.entry((section, index)).or_insert_with(|| {
            let body = &core.document.sections.get(section)?.paragraphs;
            // Endnotes have the numbers after the last paragraph.
            let notes = &core.pagination.get(section)?.endnote_paragraphs;
            let paragraph = body
                .get(index)
                .or_else(|| notes.get(index.checked_sub(body.len())?))?;
            paragraph_content_digest(paragraph)
        })
    }

    fn page(&mut self, global: u32, page: &PageContent) -> Option<u64> {
        // No `..`: a new field cannot be forgotten.
        let PageContent {
            page_index: _,
            page_number,
            section_index,
            layout,
            column_contents,
            active_header,
            active_footer,
            page_number_restarted: _,
            page_number_pos,
            page_hide,
            footnotes,
            active_master_page,
            extra_master_pages,
            ladder_band_tables: _,
        } = page;
        let core = self.core;
        let section = *section_index;
        // Linked text boxes show text of another place.
        if !core.get_overflow_links(section).is_empty() {
            return None;
        }
        let mut hasher = Fold::new();
        let h = &mut hasher;
        (page_number, core.page_count(), &core.file_name).hash(h);
        hash_debug(&(layout, page_number_pos, page_hide), h);
        (core.show_paragraph_marks, core.show_control_codes).hash(h);
        (core.show_pictures, core.clip_enabled, core.debug_overlay).hash(h);
        for (is_header, reference) in [(true, active_header), (false, active_footer)] {
            core.hidden_header_footer
                .contains(&(global, is_header))
                .hash(h);
            match reference {
                Some(reference) => self.header_or_footer(reference, h)?,
                None => h.write_u8(0),
            }
        }
        for master in active_master_page.iter().chain(extra_master_pages) {
            let pages = &core
                .document
                .sections
                .get(master.section_index)?
                .section_def;
            self.paragraphs(
                &pages.master_pages.get(master.master_page_index)?.paragraphs,
                h,
            )?;
        }
        for note in footnotes {
            let mut note = note.clone();
            let index = match &mut note.source {
                FootnoteSource::Body { para_index, .. }
                | FootnoteSource::TableCell { para_index, .. }
                | FootnoteSource::NestedTableCell { para_index, .. }
                | FootnoteSource::ShapeTextBox { para_index, .. } => std::mem::take(para_index),
            };
            self.paragraph(section, index)?.hash(h);
            hash_debug(&note, h);
        }
        for column in column_contents {
            self.column(section, column, h)?;
        }
        Some(hasher.finish())
    }

    fn column(&mut self, section: usize, column: &ColumnContent, h: &mut Fold) -> Option<()> {
        let core = self.core;
        hash_debug(&column.zone_layout, h);
        (column.column_index, column.items.len()).hash(h);
        for item in &column.items {
            let mut item = item.clone();
            let index = match &mut item {
                PageItem::FullParagraph { para_index }
                | PageItem::PartialParagraph { para_index, .. }
                | PageItem::Table { para_index, .. }
                | PageItem::PartialTable { para_index, .. }
                | PageItem::Shape { para_index, .. } => std::mem::take(para_index),
                PageItem::EndnoteSeparator { .. } => {
                    hash_debug(&item, h);
                    continue;
                }
            };
            hash_debug(&item, h);
            self.paragraph(section, index)?.hash(h);
            if matches!(item, PageItem::PartialParagraph { .. }) {
                // The numbers of the lines mean this division of the text.
                let own = (column.computed_paragraphs.get(&index))
                    .or_else(|| column.host_compositions.get(&index).map(Arc::as_ref))
                    .or_else(|| core.section_render_composed(section).get(index));
                for line in own.iter().flat_map(|composed| &composed.lines) {
                    line.char_start.hash(h);
                }
            }
            if let Some(field) = &core.active_field {
                if (field.section_idx, field.para_idx) == (section, index) {
                    hash_debug(&(field.control_idx, &field.cell_path), h);
                }
            }
            // Text beside a table has no item of its own.
            for beside in &core.pagination[section].wrap_around_paras {
                if beside.table_para_index == index {
                    (beside.has_text, beside.start_line, beside.end_line).hash(h);
                    self.paragraph(section, beside.para_index)?.hash(h);
                }
            }
        }
        Some(())
    }

    fn header_or_footer(&mut self, reference: &HeaderFooterRef, h: &mut Fold) -> Option<()> {
        let HeaderFooterRef {
            para_index,
            control_index,
            source_section_index,
            table_path,
        } = reference;
        if !table_path.is_empty() {
            hash_debug(&(control_index, table_path), h);
            self.paragraph(*source_section_index, *para_index)?.hash(h);
            return Some(());
        }
        let source = self.core.document.sections.get(*source_section_index)?;
        match source
            .paragraphs
            .get(*para_index)?
            .controls
            .get(*control_index)?
        {
            Control::Header(header) => self.paragraphs(&header.paragraphs, h),
            Control::Footer(footer) => self.paragraphs(&footer.paragraphs, h),
            _ => None,
        }
    }

    fn paragraphs(&mut self, paragraphs: &[Paragraph], h: &mut Fold) -> Option<()> {
        paragraphs.len().hash(h);
        for paragraph in paragraphs {
            paragraph_content_digest(paragraph)?.hash(h);
        }
        Some(())
    }
}

impl DocumentCore {
    /// The fonts of all pages. Only the pages with new content are built.
    pub fn used_fonts(&self) -> Result<UsedFonts, HwpError> {
        let mut kept = self.kept_page_fonts.borrow_mut();
        let store = &mut kept.0[usize::from(self.canvas_metrics_active())];
        let styles = StyleDigests::of(&self.styles);
        if !styles.only_adds_to(&store.styles) {
            store.pages.clear();
        }
        store.styles = styles;
        let before = std::mem::take(&mut store.pages);
        let mut contents = Contents {
            core: self,
            known: HashMap::new(),
        };
        let mut all = UsedFonts::default();
        let pages = self.pagination.iter().flat_map(|section| &section.pages);
        for (number, page) in (0..).zip(pages) {
            let key = contents.page(number, page);
            let known = key.and_then(|key| {
                (store.pages.get(&key))
                    .or_else(|| before.get(&key))
                    .cloned()
            });
            let fonts = match known {
                Some(fonts) => fonts,
                None => {
                    let tree = self.build_canvas_page_layer_tree_shared_with_profile(
                        number,
                        RenderProfile::Screen,
                    )?;
                    Arc::new(UsedFonts::of(&tree))
                }
            };
            all.add(&fonts);
            if let Some(key) = key {
                store.pages.insert(key, fonts);
            }
        }
        Ok(all)
    }
}
