//! Session-local measurements for glyphs missing from the embedded metrics DB.
//!
//! These are natural advances, not ink bounds or document spacing. Providers prepare
//! a complete batch outside layout; consumers use an immutable, generation-bound
//! snapshot. Backend measurements do not identify an exact font face.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};
use unicode_segmentation::UnicodeSegmentation;

use super::kept::{lock, Fold, FoldBuilder};
use super::TextStyle;

/// 실제 backend의 전진이 확인되지 않은 추정 폭만 보충 측정으로 대체한다.
/// 원 face의 실제 글리프 폭과 명시적인 HWP 규칙은 유지한다. 선언 체인의 다른
/// face에서 빌린 폭과 좁은 문장부호 overlay는 선택된 프로그램의 전진을 입증하지
/// 않는다. Canvas 측정으로 원 face의 형식을 TrueType으로 승격하지 않는다.
pub(crate) fn accepts_prepared_glyph_advance(width_source: &str) -> bool {
    matches!(
        width_source,
        "heuristicHalfwidth" | "declaredGlyphFallbackMetric" | "metricNarrowPunctuationOverlay"
    )
}

pub const MAX_SUPPLEMENTAL_ENTRIES: usize = 4096;
pub const MAX_SUPPLEMENTAL_KEY_BYTES: usize = 4 * 1024 * 1024;
const MAX_FONT_BYTES: usize = 32 * 1024 * 1024;
const MAX_TOTAL_FONT_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricBackend {
    Canvas2d,
    CanvasKit,
    NativeSkia,
    Svg,
}

/// Generation counters belong to the rendering session, not the saved document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetricContext {
    pub document_generation: u64,
    pub font_generation: u64,
    pub backend: MetricBackend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricError {
    EditInProgress,
    ContextMismatch,
    InvalidStyle,
    UnsupportedCluster,
    InvalidAdvance,
    InvalidDescriptor,
    MalformedFont,
    MissingGlyph,
    LimitExceeded,
    DuplicateKey,
}

/// Paint must consume this evidence too. A verified source is not, by itself,
/// proof that a particular backend has loaded the font.
#[derive(Debug, Clone)]
pub enum MetricEvidence {
    BackendMeasured {
        descriptor: String,
    },
    VerifiedSource {
        sha256: [u8; 32],
        face_index: u32,
        glyph_id: u16,
        bytes: Arc<[u8]>,
    },
}

impl PartialEq for MetricEvidence {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::BackendMeasured { descriptor: a }, Self::BackendMeasured { descriptor: b }) => {
                a == b
            }
            (
                Self::VerifiedSource {
                    sha256: a,
                    face_index: af,
                    glyph_id: ag,
                    ..
                },
                Self::VerifiedSource {
                    sha256: b,
                    face_index: bf,
                    glyph_id: bg,
                    ..
                },
            ) => a == b && af == bf && ag == bg,
            _ => false,
        }
        // Hashes are computed from validated bytes by the private entry builder.
        // Do not compare a multi-MiB font payload again for every cached glyph.
    }
}

type StyleKey = (u64, u64, bool, bool, char);

#[derive(Debug, Clone, PartialEq)]
pub struct SupplementalMetric {
    family: String,
    size_bits: u64,
    ratio_bits: u64,
    bold: bool,
    italic: bool,
    character: char,
    natural_advance_px: f64,
    evidence: MetricEvidence,
}

fn effective_size(style: &TextStyle) -> Result<f64, MetricError> {
    if !style.font_size.is_finite() || style.font_size <= 0.0 || style.font_family.is_empty() {
        return Err(MetricError::InvalidStyle);
    }
    Ok(style.script_draw_metrics(style.font_size, 0.0).0)
}

fn ratio_key(style: &TextStyle) -> Result<u64, MetricError> {
    if !style.ratio.is_finite() {
        return Err(MetricError::InvalidStyle);
    }
    // Match layout and paint's existing nonpositive-ratio fallback.
    Ok(if style.ratio > 0.0 { style.ratio } else { 1.0 }.to_bits())
}

fn single_scalar_cluster(text: &str) -> Result<char, MetricError> {
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) if !ch.is_control() => Ok(ch),
        _ => Err(MetricError::UnsupportedCluster),
    }
}

impl SupplementalMetric {
    /// Canvas measureText returns an advance at the actual (possibly condensed)
    /// CSS size. Convert it once before the common layout applies document ratio.
    /// The owner must still verify session/backend and normal positioned-paint
    /// capability; this constructor is not permission to reuse another backend.
    pub fn from_canvas_measurement(
        style: &TextStyle,
        cluster: &str,
        requested_descriptor: &str,
        resolved_descriptor: String,
        measured_advance_px: f64,
    ) -> Result<Self, MetricError> {
        effective_size(style)?;
        ratio_key(style)?;
        if style.font_family.len() > MAX_SUPPLEMENTAL_KEY_BYTES
            || requested_descriptor.len() > MAX_SUPPLEMENTAL_KEY_BYTES
            || resolved_descriptor.len() > MAX_SUPPLEMENTAL_KEY_BYTES
        {
            return Err(MetricError::LimitExceeded);
        }
        let font = super::canvas_text_font::CanvasTextFont::for_positioned_text(style, 0.0);
        if requested_descriptor != font.descriptor() {
            return Err(MetricError::InvalidDescriptor);
        }
        let natural = font
            .natural_advance(measured_advance_px)
            .ok_or(MetricError::InvalidAdvance)?;
        Self::backend_measured(style, cluster, resolved_descriptor, natural)
    }

    /// The descriptor must be the final Canvas2D paint descriptor, not a presence
    /// probe. The provider is responsible for measuring after fonts are ready.
    pub fn backend_measured(
        style: &TextStyle,
        cluster: &str,
        descriptor: String,
        natural_advance_px: f64,
    ) -> Result<Self, MetricError> {
        if descriptor.is_empty() || descriptor.chars().any(char::is_control) {
            return Err(MetricError::InvalidDescriptor);
        }
        Self::new(
            style,
            cluster,
            natural_advance_px,
            MetricEvidence::BackendMeasured { descriptor },
        )
    }

    /// Read the selected face's cmap and hmtx; never synthesize a square advance.
    /// Call outside the layout/paint hot path. The provider selects the style face.
    pub fn from_font(
        style: &TextStyle,
        cluster: &str,
        bytes: Arc<[u8]>,
        face_index: u32,
    ) -> Result<Self, MetricError> {
        if bytes.len() > MAX_FONT_BYTES {
            return Err(MetricError::LimitExceeded);
        }
        let character = single_scalar_cluster(cluster)?;
        let size = effective_size(style)?;
        let face =
            ttf_parser::Face::parse(&bytes, face_index).map_err(|_| MetricError::MalformedFont)?;
        let glyph = face
            .glyph_index(character)
            .filter(|id| id.0 != 0)
            .ok_or(MetricError::MissingGlyph)?;
        let advance = face
            .glyph_hor_advance(glyph)
            .ok_or(MetricError::MissingGlyph)?;
        let natural_advance_px = f64::from(advance) * size / f64::from(face.units_per_em());
        let evidence = MetricEvidence::VerifiedSource {
            sha256: Sha256::digest(&bytes).into(),
            face_index,
            glyph_id: glyph.0,
            bytes,
        };
        Self::new(style, cluster, natural_advance_px, evidence)
    }

    fn new(
        style: &TextStyle,
        cluster: &str,
        natural_advance_px: f64,
        evidence: MetricEvidence,
    ) -> Result<Self, MetricError> {
        if !natural_advance_px.is_finite() || natural_advance_px < 0.0 {
            return Err(MetricError::InvalidAdvance);
        }
        let descriptor_bytes = match &evidence {
            MetricEvidence::BackendMeasured { descriptor } => descriptor.len(),
            _ => 0,
        };
        if style.font_family.len() + descriptor_bytes + cluster.len() > MAX_SUPPLEMENTAL_KEY_BYTES {
            return Err(MetricError::LimitExceeded);
        }
        Ok(Self {
            family: style.font_family.clone(),
            size_bits: effective_size(style)?.to_bits(),
            ratio_bits: ratio_key(style)?,
            bold: style.bold,
            italic: style.italic,
            character: single_scalar_cluster(cluster)?,
            natural_advance_px,
            evidence,
        })
    }

    pub fn natural_advance_px(&self) -> f64 {
        self.natural_advance_px
    }

    pub fn evidence(&self) -> &MetricEvidence {
        &self.evidence
    }

    /// Exact descriptor prepared by Canvas, never an inferred fallback face name.
    pub fn canvas_descriptor(&self) -> Option<&str> {
        match &self.evidence {
            MetricEvidence::BackendMeasured { descriptor } => Some(descriptor),
            MetricEvidence::VerifiedSource { .. } => None,
        }
    }

    pub fn width_source(&self) -> &'static str {
        match self.evidence {
            MetricEvidence::BackendMeasured { .. } => "supplementalBackendMeasured",
            MetricEvidence::VerifiedSource { .. } => "supplementalVerifiedSource",
        }
    }

    fn key(&self) -> StyleKey {
        (
            self.size_bits,
            self.ratio_bits,
            self.bold,
            self.italic,
            self.character,
        )
    }

    fn is(&self, family: &str, key: &StyleKey) -> bool {
        self.family == family && self.key() == *key
    }

    fn key_bytes(&self) -> usize {
        let descriptor = self.canvas_descriptor().map_or(0, str::len);
        self.family.len() + self.character.len_utf8() + descriptor
    }

    pub(crate) fn request_key(&self) -> String {
        Sha256::digest(format!("{:?}", (&self.family, self.key())))
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

type Families = BTreeMap<String, BTreeMap<StyleKey, Arc<SupplementalMetric>>>;

/// More letters without a width than the pages of a long document ask for.
const MAX_MISSED: usize = 1 << 16;

/// What a snapshot learns after it was made.
#[derive(Debug, Default)]
struct Later {
    /// Widths of letters that no layout asked for before. Thus no layout and no kept width depends on them.
    added: HashMap<u64, Arc<SupplementalMetric>, FoldBuilder>,
    added_bytes: usize,
    /// Letters that a layout or a painter asked for without success.
    missed: HashSet<u64, FoldBuilder>,
    /// There were too many missed letters for the list, so each letter can be one of them.
    missed_any: bool,
}

#[derive(Debug)]
pub struct SupplementalMetricSnapshot {
    context: MetricContext,
    active: AtomicBool,
    families: Families,
    key_bytes: usize,
    later: Mutex<Later>,
}

fn letter_digest(family: &str, key: &StyleKey) -> u64 {
    let mut hasher = Fold::new();
    (family, key).hash(&mut hasher);
    hasher.finish()
}

impl PartialEq for SupplementalMetricSnapshot {
    fn eq(&self, other: &Self) -> bool {
        // TextStyle equality is frequent; entries are immutable and shared.
        std::ptr::eq(self, other)
    }
}

impl SupplementalMetricSnapshot {
    pub fn context(&self) -> MetricContext {
        self.context
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }

    /// The width of a letter for a layout or a painter. Without a width, the letter counts as missed.
    pub fn lookup(
        &self,
        context: MetricContext,
        style: &TextStyle,
        character: char,
    ) -> Option<Arc<SupplementalMetric>> {
        if context != self.context || !self.is_active() {
            return None;
        }
        let key = lookup_key(style, character)?;
        let family = style.font_family.as_str();
        if let Some(metric) = self.families.get(family).and_then(|known| known.get(&key)) {
            return Some(Arc::clone(metric));
        }
        let digest = letter_digest(family, &key);
        let mut later = lock(&self.later);
        if let Some(metric) = later.added.get(&digest) {
            return metric.is(family, &key).then(|| Arc::clone(metric));
        }
        if later.missed.len() < MAX_MISSED {
            later.missed.insert(digest);
        } else {
            later.missed_any = true;
        }
        None
    }

    /// The width that a letter has here. It does not count as a question of a layout.
    pub(crate) fn known(
        &self,
        style: &TextStyle,
        character: char,
    ) -> Option<Arc<SupplementalMetric>> {
        if !self.is_active() {
            return None;
        }
        let key = lookup_key(style, character)?;
        let family = style.font_family.as_str();
        if let Some(metric) = self.families.get(family).and_then(|known| known.get(&key)) {
            return Some(Arc::clone(metric));
        }
        let later = lock(&self.later);
        let metric = later.added.get(&letter_digest(family, &key))?;
        metric.is(family, &key).then(|| Arc::clone(metric))
    }

    /// Adds widths that no layout asked for yet. Everything that was made with this snapshot stays correct. False:
    /// nothing is added, because a layout already went without one of these letters, or because there are too many.
    pub(crate) fn add(&self, metrics: Vec<SupplementalMetric>) -> bool {
        if !self.is_active() {
            return false;
        }
        let mut later = lock(&self.later);
        let known = self.families.values().map(BTreeMap::len).sum::<usize>() + later.added.len();
        let bytes: usize = metrics.iter().map(SupplementalMetric::key_bytes).sum();
        if later.missed_any
            || known + metrics.len() > MAX_SUPPLEMENTAL_ENTRIES
            || self.key_bytes + later.added_bytes + bytes > MAX_SUPPLEMENTAL_KEY_BYTES
        {
            return false;
        }
        let digests: Vec<u64> = metrics
            .iter()
            .map(|metric| letter_digest(&metric.family, &metric.key()))
            .collect();
        if digests
            .iter()
            .any(|digest| later.missed.contains(digest) || later.added.contains_key(digest))
        {
            return false;
        }
        later.added_bytes += bytes;
        later
            .added
            .extend(digests.into_iter().zip(metrics.into_iter().map(Arc::new)));
        true
    }

    fn has_exactly(&self, families: &Families) -> bool {
        let later = lock(&self.later);
        if later.added.is_empty() {
            return self.families == *families;
        }
        let mut all = self.families.clone();
        for metric in later.added.values() {
            all.entry(metric.family.clone())
                .or_default()
                .insert(metric.key(), Arc::clone(metric));
        }
        all == *families
    }
}

fn lookup_key(style: &TextStyle, character: char) -> Option<StyleKey> {
    Some((
        effective_size(style).ok()?.to_bits(),
        ratio_key(style).ok()?,
        style.bold,
        style.italic,
        character,
    ))
}

/// Single-session owner. Failed batches leave the previous snapshot intact.
/// Reset invalidates even snapshots retained by old styles; the owner must also
/// discard the associated layout/paint caches before rendering the next frame.
pub struct SupplementalMetricStore {
    context: MetricContext,
    snapshot: Option<Arc<SupplementalMetricSnapshot>>,
}

impl SupplementalMetricStore {
    pub fn new(context: MetricContext) -> Self {
        Self {
            context,
            snapshot: None,
        }
    }

    pub fn snapshot(&self) -> Option<Arc<SupplementalMetricSnapshot>> {
        self.snapshot.clone()
    }

    pub fn replace(
        &mut self,
        context: MetricContext,
        entries: Vec<SupplementalMetric>,
    ) -> Result<(), MetricError> {
        if context != self.context {
            return Err(MetricError::ContextMismatch);
        }
        if entries.len() > MAX_SUPPLEMENTAL_ENTRIES {
            return Err(MetricError::LimitExceeded);
        }
        let mut families = Families::new();
        let mut sources: BTreeMap<[u8; 32], Arc<[u8]>> = BTreeMap::new();
        let mut key_bytes = 0;
        let mut font_bytes = 0;
        for mut entry in entries {
            key_bytes += entry.key_bytes();
            match &mut entry.evidence {
                MetricEvidence::BackendMeasured { .. } => {
                    if context.backend != MetricBackend::Canvas2d {
                        return Err(MetricError::ContextMismatch);
                    }
                }
                MetricEvidence::VerifiedSource { sha256, bytes, .. } => {
                    if let Some(shared) = sources.get(sha256) {
                        *bytes = Arc::clone(shared);
                    } else {
                        font_bytes += bytes.len();
                        sources.insert(*sha256, Arc::clone(bytes));
                    }
                }
            }
            if key_bytes > MAX_SUPPLEMENTAL_KEY_BYTES || font_bytes > MAX_TOTAL_FONT_BYTES {
                return Err(MetricError::LimitExceeded);
            }
            if families
                .entry(entry.family.clone())
                .or_default()
                .insert(entry.key(), Arc::new(entry))
                .is_some()
            {
                return Err(MetricError::DuplicateKey);
            }
        }
        // Identical registrations do not invalidate styles or require a relayout.
        if self
            .snapshot
            .as_ref()
            .is_some_and(|old| old.has_exactly(&families))
        {
            return Ok(());
        }
        self.invalidate();
        self.snapshot = Some(Arc::new(SupplementalMetricSnapshot {
            context,
            active: AtomicBool::new(true),
            families,
            key_bytes,
            later: Mutex::default(),
        }));
        Ok(())
    }

    pub fn bind_style(
        &self,
        context: MetricContext,
        style: &mut TextStyle,
    ) -> Result<(), MetricError> {
        if context != self.context {
            return Err(MetricError::ContextMismatch);
        }
        style.supplemental_metrics = self.snapshot();
        Ok(())
    }

    pub fn reset_context(&mut self, context: MetricContext) {
        self.invalidate();
        self.context = context;
    }

    fn invalidate(&mut self) {
        if let Some(old) = self.snapshot.take() {
            old.active.store(false, Ordering::Release);
        }
    }
}

impl Drop for SupplementalMetricStore {
    fn drop(&mut self) {
        self.invalidate();
    }
}

/// The width that the canvas measured for this text, if it is one letter.
pub fn canvas_measured_metric(style: &TextStyle, cluster: &str) -> Option<Arc<SupplementalMetric>> {
    let ch = single_scalar_cluster(cluster).ok()?;
    let snapshot = style.supplemental_metrics.as_ref()?;
    snapshot
        .lookup(snapshot.context(), style, ch)
        .filter(|metric| metric.canvas_descriptor().is_some())
}

/// The current publication contract is scalar-positioned. Multi-scalar graphemes
/// must stay wholly on the old path, rather than partially replacing one scalar.
/// No additional segmentation/allocation occurs without an active snapshot.
pub(crate) fn standalone_scalar_mask(text: &str, style: &TextStyle) -> Option<Vec<bool>> {
    match standalone_scalar_mask_with_storage(text, style, &crate::storage::Unbounded) {
        Ok(value) => value,
        Err(never) => match never {},
    }
}

pub(crate) fn standalone_scalar_mask_with_storage<S: crate::storage::Storage>(
    text: &str,
    style: &TextStyle,
    storage: &S,
) -> Result<Option<Vec<bool>>, S::Error> {
    crate::storage::with_optional(|failure| {
        if !style.supplemental_metrics.as_ref()?.is_active() {
            return None;
        }
        crate::storage::optional(try_scalar_eligibility(text, storage), failure)
    })
}

/// One Unicode grapheme policy for paragraph preparation and local measurement.
pub(crate) fn scalar_eligibility(text: &str) -> Vec<bool> {
    match try_scalar_eligibility(text, &crate::renderer::style_resolver::storage::Unbounded) {
        Ok(value) => value,
        Err(never) => match never {},
    }
}
pub(crate) fn try_scalar_eligibility<S: crate::renderer::style_resolver::storage::Storage>(
    text: &str,
    storage: &S,
) -> Result<Vec<bool>, S::Error> {
    storage.collect(text.graphemes(true).flat_map(|g| {
        let count = g.chars().count();
        std::iter::repeat_n(count == 1, count)
    }))
}
