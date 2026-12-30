//! Project logical paragraph graphemes across style/language and stored-line splits.
use super::{ComposedParagraph, ComposedTextRun, SpaceMetric};
use crate::renderer::kept::{lock, FoldBuilder};
use crate::renderer::supplemental_metrics::scalar_eligibility;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// 표시 글자는 같지만 원본 저장 표기에 따라 전진이 다른 글자의 위치.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct SourceScalars<'a> {
    literal_figure_spaces: &'a [usize],
    unpaired_surrogates: &'a [(usize, u16)],
}

impl<'a> SourceScalars<'a> {
    pub(crate) fn of(para: &'a crate::model::paragraph::Paragraph) -> Self {
        Self {
            literal_figure_spaces: &para.literal_figure_spaces,
            unpaired_surrogates: &para.unpaired_surrogates,
        }
    }

    fn is_empty(self) -> bool {
        self.literal_figure_spaces.is_empty() && self.unpaired_surrogates.is_empty()
    }

    /// 원문 리터럴 U+2007 인가. HWP 코드 31 과 표시 글자가 같다.
    fn is_literal_figure_space(self, index: usize, ch: char) -> bool {
        ch == '\u{2007}' && self.literal_figure_spaces.binary_search(&index).is_ok()
    }

    /// 혼자 남은 하위 서로게이트인가. 실제 U+25A1 과 표시 글자가 같지만 전진하지 않는다.
    /// 상위 반쪽은 한컴 2020 Print 에서 `□` 의 전각 전진을 유지한다(19211507 1쪽).
    fn is_unpaired_low_surrogate(self, index: usize, ch: char) -> bool {
        ch == '\u{25A1}'
            && self
                .unpaired_surrogates
                .binary_search_by_key(&index, |&(position, _)| position)
                .is_ok_and(|found| is_low_surrogate(self.unpaired_surrogates[found].1))
    }
}

/// UTF-16 하위 서로게이트 코드 단위인가.
pub(crate) fn is_low_surrogate(unit: u16) -> bool {
    (0xDC00..=0xDFFF).contains(&unit)
}

/// A letter style for new lines, with the widths of its letters. All letters with the same key share it.
pub(crate) struct MeasuredStyle {
    style: super::TextStyle,
    space: SpaceMetric,
    unspaced: OnceLock<super::TextStyle>,
    space_advances: OnceLock<(f64, f64)>,
    letters: Mutex<HashMap<char, LetterWidth, FoldBuilder>>,
}

#[derive(Clone, Copy)]
struct LetterWidth {
    advance: f64,
    /// The part that the letter spacing adds.
    spacing: f64,
}

/// More different letters than one style of a document has.
const MAX_LETTERS: usize = 1 << 13;

impl std::ops::Deref for MeasuredStyle {
    type Target = super::TextStyle;
    fn deref(&self) -> &Self::Target {
        &self.style
    }
}

impl MeasuredStyle {
    fn letter(&self, ch: char) -> LetterWidth {
        if let Some(width) = lock(&self.letters).get(&ch) {
            return *width;
        }
        crate::diagnostics::perf_counters::record_letter_measured();
        let width = LetterWidth {
            advance: super::line_breaking::reflow_scalar_width(ch, &self.style),
            spacing: self.measure_letter_spacing(ch),
        };
        let mut letters = lock(&self.letters);
        if letters.len() >= MAX_LETTERS {
            letters.clear();
        }
        letters.insert(ch, width);
        width
    }

    /// The width that a letter alone takes in a line.
    pub(super) fn advance_of(&self, ch: char) -> f64 {
        self.letter(ch).advance
    }

    /// The width that the letter spacing adds to `ch`.
    pub(super) fn letter_spacing_of(&self, ch: char) -> f64 {
        self.letter(ch).spacing
    }

    fn measure_letter_spacing(&self, ch: char) -> f64 {
        use crate::renderer::layout::{
            glyph_letter_spacing_advance_from, has_letter_spacing, without_letter_spacing,
        };
        if !has_letter_spacing(&self.style) {
            return 0.0;
        }
        let unspaced = self
            .unspaced
            .get_or_init(|| without_letter_spacing(&self.style));
        glyph_letter_spacing_advance_from(ch.encode_utf8(&mut [0; 4]), &self.style, unspaced)
    }

    /// The width of a space, and its width without letter spacing.
    pub(super) fn space_advances(&self) -> (f64, f64) {
        *self.space_advances.get_or_init(|| {
            let unspaced = super::TextStyle {
                letter_spacing: 0.0,
                ..self.style.clone()
            };
            (
                self.space.space_advance(&self.style),
                self.space.space_advance(&unspaced),
            )
        })
    }
}

/// All that can make the styles of two letters different, if the set of styles is the same.
#[derive(PartialEq, Eq, Hash, Clone, Copy)]
struct StyleKey {
    id: u32,
    /// The language that the letter takes from the letters before it.
    lang: usize,
    slot: usize,
    has_space_origin: bool,
    allows_supplemental: bool,
    literal_figure_space: bool,
    unpaired_low_surrogate: bool,
    space: SpaceMetric,
    space_of_paragraph: SpaceMetric,
    section_tab: u64,
}

/// More styles than the paragraphs of an edit use.
const MAX_STYLES: usize = 1 << 10;

/// The measured letter styles of one set of styles, which owns them.
#[derive(Default)]
pub(crate) struct LetterStyles(Mutex<HashMap<StyleKey, Arc<MeasuredStyle>, FoldBuilder>>);

impl LetterStyles {
    fn get(&self, key: &StyleKey, styles: &super::ResolvedStyleSet) -> Option<Arc<MeasuredStyle>> {
        let style = lock(&self.0).get(key).cloned()?;
        // The browser can bring its own widths after the engine measured with other ones.
        let widths = (styles.supplemental_metrics.as_ref()).filter(|_| key.allows_supplemental);
        let same = match (&style.supplemental_metrics, widths) {
            (None, None) => true,
            (Some(known), Some(widths)) => Arc::ptr_eq(known, widths),
            _ => false,
        };
        same.then_some(style)
    }

    fn insert(&self, key: StyleKey, style: Arc<MeasuredStyle>) {
        let mut known = lock(&self.0);
        if known.len() >= MAX_STYLES {
            known.clear();
        }
        known.insert(key, style);
    }

    pub(crate) fn forget(&self) {
        lock(&self.0).clear();
    }
}

/// The rules and the styles that measure the letters of one paragraph.
pub(crate) struct ParagraphMetricScope<'a> {
    /// The letters that can use supplemental widths. `None` means all letters.
    supplemental: Option<Vec<bool>>,
    space: SpaceMetric,
    chars: &'a [char],
    source_scalars: SourceScalars<'a>,
    /// The styles of this paragraph. It has few, thus a list is faster than the map of the styles.
    measured: RefCell<Vec<(StyleKey, Arc<MeasuredStyle>)>>,
}

impl<'a> ParagraphMetricScope<'a> {
    pub(crate) fn allows(&self, index: usize) -> bool {
        self.supplemental
            .as_ref()
            .is_none_or(|mask| mask.get(index).copied().unwrap_or(false))
    }
    pub(crate) fn new(chars: &'a [char], styles: &super::ResolvedStyleSet) -> Self {
        match Self::try_new(
            chars,
            styles,
            &crate::renderer::style_resolver::storage::Unbounded,
        ) {
            Ok(value) => value,
            Err(never) => match never {},
        }
    }
    pub(crate) fn try_new<S: crate::renderer::style_resolver::storage::Storage>(
        chars: &'a [char],
        styles: &super::ResolvedStyleSet,
        storage: &S,
    ) -> Result<Self, S::Error> {
        let supplemental = if styles.supplemental_metrics.is_some() {
            let text = storage.chars(chars.iter().copied())?;
            Some(crate::renderer::supplemental_metrics::try_scalar_eligibility(&text, storage)?)
        } else {
            None
        };
        Ok(Self {
            supplemental,
            space: SpaceMetric::Stored,
            chars,
            source_scalars: SourceScalars::default(),
            measured: RefCell::default(),
        })
    }

    pub(crate) fn with_space_metric(mut self, metric: SpaceMetric) -> Self {
        self.space = metric;
        self.measured.get_mut().clear();
        self
    }

    pub(crate) fn with_source_scalars(mut self, scalars: SourceScalars<'a>) -> Self {
        self.source_scalars = scalars;
        self.measured.get_mut().clear();
        self
    }

    fn key(
        &self,
        styles: &super::ResolvedStyleSet,
        id: u32,
        lang: usize,
        index: usize,
    ) -> StyleKey {
        let ch = self.chars.get(index).copied();
        let (slot, has_space_origin) = ch.map_or((lang, false), |ch| {
            super::punctuation_slots::letter_slot(ch, lang, styles, id)
        });
        StyleKey {
            id,
            lang,
            slot,
            has_space_origin,
            allows_supplemental: self.allows(index),
            literal_figure_space: ch
                .is_some_and(|ch| self.source_scalars.is_literal_figure_space(index, ch)),
            unpaired_low_surrogate: ch
                .is_some_and(|ch| self.source_scalars.is_unpaired_low_surrogate(index, ch)),
            space: styles
                .word_spacing
                .metric_at(self.chars, index)
                .unwrap_or(self.space),
            space_of_paragraph: self.space,
            section_tab: styles.section_tab_key(),
        }
    }

    /// The style of the letter at `index`, as a copy that the caller can change.
    pub(crate) fn style(
        &self,
        styles: &super::ResolvedStyleSet,
        id: u32,
        lang: usize,
        index: usize,
    ) -> super::TextStyle {
        match make_style(
            styles,
            self.key(styles, id, lang, index),
            &crate::renderer::style_resolver::storage::Unbounded,
        ) {
            Ok(style) => style,
            Err(never) => match never {},
        }
    }

    /// The style of the letter at `index`. `styles` must be the styles of this scope.
    pub(crate) fn try_style<S: crate::renderer::style_resolver::storage::Storage>(
        &self,
        styles: &super::ResolvedStyleSet,
        id: u32,
        lang: usize,
        index: usize,
        storage: &S,
    ) -> Result<Arc<MeasuredStyle>, S::Error> {
        let key = self.key(styles, id, lang, index);
        let known = self
            .measured
            .borrow()
            .iter()
            .find(|(known, _)| *known == key)
            .map(|(_, style)| style.clone());
        if let Some(style) = known {
            return Ok(style);
        }
        let kept = &styles.line_widths.letters;
        let style = match kept.get(&key, styles) {
            Some(style) => style,
            None => {
                let style = Arc::new(MeasuredStyle {
                    style: make_style(styles, key, storage)?,
                    space: self.space,
                    unspaced: OnceLock::new(),
                    space_advances: OnceLock::new(),
                    letters: Mutex::default(),
                });
                kept.insert(key, Arc::clone(&style));
                style
            }
        };
        self.measured.borrow_mut().push((key, style.clone()));
        Ok(style)
    }
}

fn make_style<S: crate::renderer::style_resolver::storage::Storage>(
    styles: &super::ResolvedStyleSet,
    key: StyleKey,
    storage: &S,
) -> Result<super::TextStyle, S::Error> {
    let mut style =
        crate::renderer::layout::try_resolved_to_text_style(styles, key.id, key.slot, storage)?;
    if key.has_space_origin {
        super::punctuation_slots::apply_space_origin(&mut style, styles, key.id, key.lang);
    }
    if !key.allows_supplemental {
        style.supplemental_metrics = None;
    }
    style.literal_figure_space = key.literal_figure_space;
    style.unpaired_low_surrogate = key.unpaired_low_surrogate;
    if key.literal_figure_space {
        style.literal_figure_space_em = styles.literal_figure_space_em(key.id, key.lang);
    }
    key.space.apply_to_style(&mut style);
    // This scope measures how new lines are filled, divided and projected.
    style.regenerated_font_metrics = true;
    Ok(style)
}

pub(super) fn preserve_boundaries(
    composed: &mut ComposedParagraph,
    text: &str,
    styles: Option<&super::ResolvedStyleSet>,
) {
    let allowed = scalar_eligibility(text);
    if allowed.iter().all(|&value| value) {
        return;
    }
    for line in &mut composed.lines {
        let mut offset = line.char_start;
        let mut runs = Vec::new();
        for run in std::mem::take(&mut line.runs) {
            if run.footnote_marker.is_some() || run.inserted_control_text {
                runs.push(ComposedTextRun {
                    supplemental_metrics_blocked: true,
                    ..run
                });
                continue;
            }
            let len = run.text.chars().count();
            let end = offset.saturating_add(len);
            if run.display_text.is_some() || run.char_overlap.is_some() {
                runs.push(ComposedTextRun {
                    supplemental_metrics_blocked: true,
                    ..run
                });
            } else if styles.is_some_and(|styles| !uses_registered_metric(&run, styles)) {
                // An unrelated supplemental entry must not subdivide this nominal run.
                runs.push(run);
            } else if let Some(mask) = allowed.get(offset..end) {
                split_run(run, mask, &mut runs);
            } else {
                // A synthetic/unmapped run cannot prove source membership.
                runs.push(ComposedTextRun {
                    supplemental_metrics_blocked: true,
                    ..run
                });
            }
            offset = end;
        }
        line.runs = runs;
    }
}

fn uses_registered_metric(run: &ComposedTextRun, styles: &super::ResolvedStyleSet) -> bool {
    let style = run.text_style(styles);
    let Some(snapshot) = &style.supplemental_metrics else {
        return false;
    };
    run.text.chars().any(|ch| {
        let Some(entry) = snapshot.lookup(snapshot.context(), &style, ch) else {
            return false;
        };
        super::super::layout::trace_char_width_decisions(&ch.to_string(), &style)
            .iter()
            .any(|decision| decision.width_source == entry.width_source())
    })
}

fn split_run(run: ComposedTextRun, allowed: &[bool], output: &mut Vec<ComposedTextRun>) {
    if let Some(&first) = allowed.first() {
        if allowed.iter().all(|&value| value == first) {
            output.push(ComposedTextRun {
                supplemental_metrics_blocked: !first,
                ..run
            });
            return;
        }
    }
    let mut boundaries = run
        .text
        .char_indices()
        .map(|(byte, _)| byte)
        .collect::<Vec<_>>();
    boundaries.push(run.text.len());
    let mut start = 0;
    for end in 1..=allowed.len() {
        if end == allowed.len() || allowed[end] != allowed[start] {
            output.push(ComposedTextRun {
                text: run.text[boundaries[start]..boundaries[end]].to_owned(),
                supplemental_metrics_blocked: !allowed[start],
                ..run.clone()
            });
            start = end;
        }
    }
    if allowed.is_empty() {
        output.push(run);
    }
}

/// 표시 글자만으로 알 수 없는 원본 표기를 표시 변환 전에 런에 전달한다.
pub(super) fn preserve_source_scalars(composed: &mut ComposedParagraph, scalars: SourceScalars) {
    match preserve_source_scalars_with_storage(composed, scalars, &crate::storage::Unbounded) {
        Ok(()) => (),
        Err(never) => match never {},
    }
}
pub(super) fn preserve_source_scalars_with_storage<S: crate::storage::Storage>(
    composed: &mut ComposedParagraph,
    scalars: SourceScalars,
    storage: &S,
) -> Result<(), S::Error> {
    if scalars.is_empty() {
        return Ok(());
    }
    for line in &mut composed.lines {
        let mut offset = line.char_start;
        let mut output = Vec::new();
        for run in std::mem::take(&mut line.runs) {
            let count = run.source_scalar_count();
            if count == 0 || !run.text.contains(['\u{2007}', '\u{25A1}']) {
                offset += count;
                storage.push(&mut output, run)?;
                continue;
            }
            let mut boundaries: Vec<usize> =
                storage.collect(run.text.char_indices().map(|(byte, _)| byte))?;
            storage.push(&mut boundaries, run.text.len())?;
            let flags: Vec<(bool, bool)> =
                storage.collect(run.text.chars().enumerate().map(|(i, ch)| {
                    (
                        scalars.is_literal_figure_space(offset + i, ch),
                        scalars.is_unpaired_low_surrogate(offset + i, ch),
                    )
                }))?;
            let mut start = 0;
            for end in 1..=flags.len() {
                if end == flags.len() || flags[end] != flags[start] {
                    storage.push(
                        &mut output,
                        ComposedTextRun {
                            text: storage.string(&run.text[boundaries[start]..boundaries[end]])?,
                            literal_figure_space: flags[start].0,
                            unpaired_low_surrogate: flags[start].1,
                            literal_soft_hyphen: run.literal_soft_hyphen,
                            ..crate::storage::try_clone(&run, storage)?
                        },
                    )?;
                    start = end;
                }
            }
            offset += count;
        }
        line.runs = output;
    }
    Ok(())
}
