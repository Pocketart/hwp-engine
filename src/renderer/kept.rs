//! What layout keeps from one pass to the next instead of finding it again.
//!
//! An address is no identity here: every pass projects a section into new copies, and a freed
//! copy can leave its address to something else. The key is a digest of everything that the
//! answer follows from.

use crate::model::paragraph::{LineSeg, Paragraph};
use crate::model::provenance::StoredGeometryPolicy;
use crate::renderer::composer::{ComposedLine, ComposedParagraph, ComposedTextRun};
use crate::renderer::layout_frame::LayoutFrame;
use crate::renderer::style_resolver::ResolvedStyleSet;
use std::collections::HashMap;
use std::fmt::Write;
use std::hash::{BuildHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

/// What was asked for in this pass and in the one before.
pub(crate) struct TwoPasses<K, V> {
    now: HashMap<K, V>,
    before: HashMap<K, V>,
}

impl<K, V> Default for TwoPasses<K, V> {
    fn default() -> Self {
        Self {
            now: HashMap::new(),
            before: HashMap::new(),
        }
    }
}

impl<K: Copy + Eq + Hash, V: Clone> TwoPasses<K, V> {
    pub(crate) fn turn(&mut self) {
        self.before = std::mem::take(&mut self.now);
    }

    pub(crate) fn get(&mut self, key: K) -> Option<V> {
        if let Some(value) = self.now.get(&key) {
            return Some(value.clone());
        }
        let value = self.before.remove(&key)?;
        self.now.insert(key, value.clone());
        Some(value)
    }

    pub(crate) fn insert(&mut self, key: K, value: V) {
        self.now.insert(key, value);
    }

    pub(crate) fn remove(&mut self, key: K) {
        self.now.remove(&key);
        self.before.remove(&key);
    }
}

pub(crate) fn lock<T>(value: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    value.lock().unwrap_or_else(|error| error.into_inner())
}

/// Folded multiplication: every field of every paragraph passes through here, which the
/// standard hasher makes slower than some of the measurements. The start is not guessable.
pub(crate) struct Fold(u64);

impl Fold {
    pub(crate) fn new() -> Self {
        static START: OnceLock<u64> = OnceLock::new();
        Self(*START.get_or_init(|| std::collections::hash_map::RandomState::new().hash_one(0)))
    }
}

impl Hasher for Fold {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write_u64(&mut self, value: u64) {
        let product = u128::from(self.0 ^ value) * 0x9E37_79B9_7F4A_7C15;
        let folded = (product as u64) ^ ((product >> 64) as u64);
        self.0 = folded.wrapping_add(self.0.rotate_left(23));
    }
    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for chunk in &mut chunks {
            self.write_u64(u64::from_le_bytes(chunk.try_into().unwrap()));
        }
        let rest = chunks.remainder();
        if !rest.is_empty() {
            let mut last = [0; 8];
            last[..rest.len()].copy_from_slice(rest);
            self.write_u64(u64::from_le_bytes(last));
        }
        self.write_u64(bytes.len() as u64);
    }
    fn write_u8(&mut self, value: u8) {
        self.write_u64(u64::from(value));
    }
    fn write_u16(&mut self, value: u16) {
        self.write_u64(u64::from(value));
    }
    fn write_u32(&mut self, value: u32) {
        self.write_u64(u64::from(value));
    }
    fn write_usize(&mut self, value: usize) {
        self.write_u64(value as u64);
    }
}

/// Makes a [`Fold`] for a map with small keys.
#[derive(Clone, Default)]
pub(crate) struct FoldBuilder;

impl BuildHasher for FoldBuilder {
    type Hasher = Fold;
    fn build_hasher(&self) -> Fold {
        Fold::new()
    }
}

struct DebugHasher<'a, H>(&'a mut H);

impl<H: Hasher> Write for DebugHasher<'_, H> {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        self.0.write(text.as_bytes());
        Ok(())
    }
}

pub(crate) fn hash_debug(value: &impl std::fmt::Debug, hasher: &mut impl Hasher) {
    let _ = write!(DebugHasher(&mut *hasher), "{value:?}");
    hasher.write_u8(0xff);
}

/// All of a composed line. The structures are taken apart without `..`, so that a new field
/// cannot be forgotten.
pub(crate) fn hash_line(line: &ComposedLine, hasher: &mut Fold) {
    let ComposedLine {
        runs,
        line_height,
        baseline_distance,
        segment_width,
        column_start,
        line_spacing,
        has_line_break,
        char_start,
    } = line;
    (line_height, baseline_distance, segment_width).hash(hasher);
    (column_start, line_spacing, has_line_break, char_start).hash(hasher);
    runs.len().hash(hasher);
    for run in runs {
        let ComposedTextRun {
            literal_soft_hyphen,
            literal_figure_space,
            unpaired_low_surrogate,
            text,
            char_style_id,
            lang_index,
            neutral_space_origin,
            char_overlap,
            footnote_marker,
            display_text,
            supplemental_metrics_blocked,
            inserted_control_text,
            space_metric,
            regenerated_font_metrics,
        } = run;
        (literal_soft_hyphen, literal_figure_space).hash(hasher);
        (unpaired_low_surrogate, text, char_style_id).hash(hasher);
        (lang_index, neutral_space_origin, footnote_marker).hash(hasher);
        (display_text, supplemental_metrics_blocked).hash(hasher);
        (inserted_control_text, regenerated_font_metrics).hash(hasher);
        hash_debug(space_metric, hasher);
        if char_overlap.is_some() {
            hash_debug(char_overlap, hasher);
        }
    }
}

/// More lines than any page can show; a document of 100 pages has some 4,000.
const MAX_WIDTHS: usize = 1 << 16;

/// Widths of lines and letters that were already measured with one set of styles, which owns them.
#[derive(Default)]
pub(crate) struct LineWidths {
    lines: Mutex<HashMap<u64, f64>>,
    pub(crate) letters: crate::renderer::composer::supplemental_clusters::LetterStyles,
}

impl LineWidths {
    pub(crate) fn key(line: &ComposedLine, section_tab_key: u64) -> u64 {
        let mut hasher = Fold::new();
        section_tab_key.hash(&mut hasher);
        hash_line(line, &mut hasher);
        hasher.finish()
    }

    pub(crate) fn get(&self, key: u64) -> Option<f64> {
        lock(&self.lines).get(&key).copied()
    }

    pub(crate) fn insert(&self, key: u64, width: f64) {
        let mut widths = lock(&self.lines);
        if widths.len() >= MAX_WIDTHS {
            widths.clear();
        }
        widths.insert(key, width);
    }

    pub(crate) fn forget(&self) {
        lock(&self.lines).clear();
        self.letters.forget();
    }
}

/// A copy is made to change something in it, so it measures for itself.
impl Clone for LineWidths {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl crate::storage::CloneWithStorage for LineWidths {
    fn clone_with_storage<S: crate::storage::Storage>(&self, _: &S) -> Result<Self, S::Error> {
        Ok(Self::default())
    }
}

impl std::fmt::Debug for LineWidths {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("LineWidths(..)")
    }
}

/// Characters, lines and exclusions of the paragraphs kept at most, in each of two halves.
const MAX_PARAGRAPH_WEIGHT: usize = 1 << 19;

/// Where the older half goes when the newer one is full: whatever was asked for since is in
/// the newer one again.
struct Weighed<V> {
    halves: TwoPasses<u64, (usize, Arc<V>)>,
    weight: usize,
}

impl<V> Default for Weighed<V> {
    fn default() -> Self {
        Self {
            halves: TwoPasses::default(),
            weight: 0,
        }
    }
}

impl<V> Weighed<V> {
    fn get(&mut self, key: u64) -> Option<Arc<V>> {
        if let Some((_, value)) = self.halves.now.get(&key) {
            return Some(Arc::clone(value));
        }
        let (weight, value) = self.halves.before.remove(&key)?;
        self.insert(key, weight, Arc::clone(&value));
        Some(value)
    }

    fn insert(&mut self, key: u64, weight: usize, value: Arc<V>) {
        // One huge paragraph would drive out all others with every letter.
        if weight > MAX_PARAGRAPH_WEIGHT / 8 {
            return;
        }
        if self.weight + weight > MAX_PARAGRAPH_WEIGHT {
            self.halves.turn();
            self.weight = 0;
        }
        self.weight += weight;
        self.halves.insert(key, (weight, value));
    }
}

/// The lines that filling a frame gave, and the frame afterwards.
type FilledFrame = (Option<Vec<LineSeg>>, LayoutFrame);

/// Composed paragraphs and broken lines, found with one set of styles, which owns them. Every
/// pass projects and formats all paragraphs of a section again, also when one letter changed.
#[derive(Default)]
pub(crate) struct KeptParagraphs {
    composed: Mutex<Weighed<ComposedParagraph>>,
    in_cells: Mutex<Weighed<ComposedParagraph>>,
    filled: Mutex<Weighed<FilledFrame>>,
}

/// All that gives the lines of a paragraph in a cell, except the paragraph and the styles.
#[derive(Clone, Copy)]
pub(crate) struct CellLines {
    pub(crate) width: f64,
    pub(crate) dpi: f64,
    pub(crate) policy: StoredGeometryPolicy,
    pub(crate) native_hwp5: bool,
    /// The cell makes its text narrower to keep it on one line.
    pub(crate) squeeze: bool,
}

/// What is asked about a paragraph: the key of the answer and its weight.
#[derive(Clone, Copy)]
pub(crate) struct ParagraphKey {
    key: u64,
    weight: usize,
}

impl KeptParagraphs {
    /// None: as fast to find again, or it has a table, whose contents are not looked through.
    fn key(paragraph: &Paragraph, styles: &ResolvedStyleSet) -> Option<(Fold, usize)> {
        if paragraph.text.is_empty() {
            return None;
        }
        let digest =
            crate::renderer::layout::table_layout::kept_measures::paragraph_digest(paragraph)?;
        let mut hasher = Fold::new();
        (digest, styles.section_tab_key()).hash(&mut hasher);
        Some((
            hasher,
            64 + paragraph.text.len() + paragraph.line_segs.len(),
        ))
    }

    pub(crate) fn composed_key(
        paragraph: &Paragraph,
        styles: &ResolvedStyleSet,
    ) -> Option<ParagraphKey> {
        let (hasher, weight) = Self::key(paragraph, styles)?;
        let key = hasher.finish();
        Some(ParagraphKey { key, weight })
    }

    pub(crate) fn filled_key(
        paragraph: &Paragraph,
        frame: &LayoutFrame,
        dpi: f64,
        styles: &ResolvedStyleSet,
    ) -> Option<ParagraphKey> {
        let (mut hasher, weight) = Self::key(paragraph, styles)?;
        (frame, dpi.to_bits()).hash(&mut hasher);
        let key = hasher.finish();
        let weight = weight + frame.weight();
        Some(ParagraphKey { key, weight })
    }

    pub(crate) fn cell_key(
        paragraph: &Paragraph,
        cell: CellLines,
        styles: &ResolvedStyleSet,
    ) -> Option<ParagraphKey> {
        let (mut hasher, weight) = Self::key(paragraph, styles)?;
        let CellLines {
            width,
            dpi,
            policy,
            native_hwp5,
            squeeze,
        } = cell;
        (width.to_bits(), dpi.to_bits()).hash(&mut hasher);
        (policy, native_hwp5, squeeze).hash(&mut hasher);
        let key = hasher.finish();
        Some(ParagraphKey { key, weight })
    }

    pub(crate) fn composed(&self, key: ParagraphKey) -> Option<Arc<ComposedParagraph>> {
        lock(&self.composed).get(key.key)
    }

    pub(crate) fn keep_composed(&self, key: ParagraphKey, composed: Arc<ComposedParagraph>) {
        lock(&self.composed).insert(key.key, key.weight, composed);
    }

    pub(crate) fn in_cell(&self, key: ParagraphKey) -> Option<Arc<ComposedParagraph>> {
        lock(&self.in_cells).get(key.key)
    }

    pub(crate) fn keep_in_cell(&self, key: ParagraphKey, composed: Arc<ComposedParagraph>) {
        lock(&self.in_cells).insert(key.key, key.weight, composed);
    }

    pub(crate) fn filled(&self, key: ParagraphKey) -> Option<FilledFrame> {
        let kept = lock(&self.filled).get(key.key)?;
        Some(FilledFrame::clone(&kept))
    }

    pub(crate) fn keep_filled(
        &self,
        key: ParagraphKey,
        lines: &Option<Vec<LineSeg>>,
        frame: &LayoutFrame,
    ) {
        let value = Arc::new((lines.clone(), frame.clone()));
        lock(&self.filled).insert(key.key, key.weight, value);
    }

    pub(crate) fn forget(&self) {
        *lock(&self.composed) = Weighed::default();
        *lock(&self.in_cells) = Weighed::default();
        *lock(&self.filled) = Weighed::default();
    }
}

/// A copy is made to change something in it, so it finds its own answers.
impl Clone for KeptParagraphs {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl crate::storage::CloneWithStorage for KeptParagraphs {
    fn clone_with_storage<S: crate::storage::Storage>(&self, _: &S) -> Result<Self, S::Error> {
        Ok(Self::default())
    }
}

impl std::fmt::Debug for KeptParagraphs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KeptParagraphs(..)")
    }
}
